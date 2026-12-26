//! FEFO (First-Expiry First-Out) inventory deduction engine.
//!
//! Stock moves through batch/lot lanes: purchases create lanes
//! (`inventory_batches`), sales/shipping deduct from the lane whose expiry is
//! soonest (`NULL` expiry = never, deducted last), and returns/cancellations
//! restore the exact lanes they were taken from wherever possible.
//!
//! Every lane move is written to `inventory_transactions` with a `batch_id`, so
//! the movement ledger and the batch on-hand balance stay perfectly consistent.
//! When a product has no lanes yet (legacy data), a product-level ledger row
//! (batch_id NULL) is written so nothing silently disappears.

use sqlx::{Postgres, Transaction};
use uuid::Uuid;

/// Products have no lanes; `f64` arithmetic needs an explicit tolerance.
const EPSILON: f64 = 1e-9;

/// What to do when the shelf (as the system knows it) cannot cover a deduction.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shortage {
    /// Refuse, and never sell expired batches. Used by live billing.
    Reject,
    /// Refuse on shortage but allow expired batches — damage, write-offs and
    /// goods going back to a supplier.
    RejectAllowExpired,
    /// Take what exists and let stock go negative. Used for offline bills: the
    /// customer already left with the goods, so the bill must be recorded and
    /// the mismatch surfaced for a stock count.
    Record,
}

/// Deduct `qty` from `product_id` for a live sale. See [`deduct`].
pub async fn deduct_fefo(
    tx: &mut Transaction<'_, Postgres>,
    product_id: Uuid,
    qty: f64,
    transaction_type: &str,
    reference_type: &str,
    reference_id: Uuid,
    performed_by: Option<Uuid>,
) -> Result<(Vec<(Option<Uuid>, f64)>, f64), String> {
    deduct(tx, product_id, qty, transaction_type, reference_type, reference_id, performed_by, Shortage::Reject).await
}

/// Deduct `qty` from `product_id` stock, consuming batches FEFO.
///
/// Returns `(batch_moves, new_stock)` where each batch move is
/// `(Some(batch_id), amount)` and product-level fallback is `(None, amount)`.
#[allow(clippy::too_many_arguments)]
pub async fn deduct(
    tx: &mut Transaction<'_, Postgres>,
    product_id: Uuid,
    qty: f64,
    transaction_type: &str,
    reference_type: &str,
    reference_id: Uuid,
    performed_by: Option<Uuid>,
    shortage: Shortage,
) -> Result<(Vec<(Option<Uuid>, f64)>, f64), String> {
    if !qty.is_finite() || qty <= 0.0 {
        return Err("FEFO deduction quantity must be positive".to_string());
    }

    // The product row is the lock for all of its batches.
    let stock: Option<f64> =
        sqlx::query_scalar("SELECT stock_quantity FROM products WHERE id = $1 FOR UPDATE")
            .bind(product_id)
            .fetch_optional(&mut **tx)
            .await
            .map_err(|e| format!("FEFO stock lock failed: {e}"))?;
    let stock = stock.ok_or_else(|| "Product not found for FEFO deduction".to_string())?;

    // Offline sales use expired batches only after everything still in date.
    let batches: Vec<(Uuid, f64, bool)> = sqlx::query_as(
        r#"
        SELECT id, quantity_on_hand, COALESCE(expiry_date < CURRENT_DATE, FALSE) AS expired
        FROM inventory_batches
        WHERE product_id = $1 AND quantity_on_hand > 0
        ORDER BY (CASE WHEN $2 THEN COALESCE(expiry_date < CURRENT_DATE, FALSE) END) ASC,
                 (expiry_date IS NULL) ASC, expiry_date ASC, created_at ASC
        FOR UPDATE
        "#,
    )
    .bind(product_id)
    .bind(shortage == Shortage::Record)
    .fetch_all(&mut **tx)
    .await
    .map_err(|e| format!("FEFO batch lookup failed: {e}"))?;

    let expired: f64 = batches.iter().filter(|b| b.2).map(|b| b.1).sum();
    let available = if shortage == Shortage::Reject { stock - expired } else { stock };
    if shortage != Shortage::Record && available + EPSILON < qty {
        return Err(if available < stock {
            format!("insufficient stock: {expired} of {stock} on hand is expired")
        } else {
            "insufficient stock".to_string()
        });
    }

    let mut remaining = qty;
    let mut moves: Vec<(Option<Uuid>, f64)> = Vec::new();

    for (batch_id, on_hand, is_expired) in batches {
        if remaining <= EPSILON {
            break;
        }
        if is_expired && shortage == Shortage::Reject {
            continue;
        }
        let take = on_hand.min(remaining);

        sqlx::query(
            "UPDATE inventory_batches SET quantity_on_hand = quantity_on_hand - $1 WHERE id = $2",
        )
        .bind(take)
        .bind(batch_id)
        .execute(&mut **tx)
        .await
        .map_err(|e| format!("FEFO batch update failed: {e}"))?;

        sqlx::query(
            r#"
            INSERT INTO inventory_transactions
                (product_id, transaction_type, reference_type, reference_id,
                 quantity_change, quantity_before, quantity_after, batch_id, performed_by)
            VALUES ($1, $2, $3, $4, -$5, $6, $7, $8, $9)
            "#,
        )
        .bind(product_id)
        .bind(transaction_type)
        .bind(reference_type)
        .bind(reference_id)
        .bind(take)
        .bind(on_hand)
        .bind(on_hand - take)
        .bind(batch_id)
        .bind(performed_by)
        .execute(&mut **tx)
        .await
        .map_err(|e| format!("FEFO ledger insert failed: {e}"))?;

        moves.push((Some(batch_id), take));
        remaining -= take;
    }

    if remaining > EPSILON {
        // Legacy overflow — no lane left, record at product level so the
        // movement timestamp and totals still appear in history.
        sqlx::query(
            r#"
            INSERT INTO inventory_transactions
                (product_id, transaction_type, reference_type, reference_id,
                 quantity_change, quantity_before, quantity_after, performed_by)
            VALUES ($1, $2, $3, $4, -$5, $6, $7, $8)
            "#,
        )
        .bind(product_id)
        .bind(transaction_type)
        .bind(reference_type)
        .bind(reference_id)
        .bind(remaining)
        .bind(stock - (qty - remaining))
        .bind(stock - qty)
        .bind(performed_by)
        .execute(&mut **tx)
        .await
        .map_err(|e| format!("FEFO fallback ledger insert failed: {e}"))?;

        moves.push((None, remaining));
    }

    sqlx::query("UPDATE products SET stock_quantity = stock_quantity - $1 WHERE id = $2")
        .bind(qty)
        .bind(product_id)
        .execute(&mut **tx)
        .await
        .map_err(|e| format!("FEFO product stock update failed: {e}"))?;

    Ok((moves, stock - qty))
}

/// Add `qty` back to a product, restoring the exact batch lanes that an earlier
/// `reference_type`/`reference_id` (e.g. a sale) consumed. Falls back to a
/// product-level top-up when the reference left no lane trail. Lanes already restored by an earlier partial
/// return are not restored twice.
///
/// Returns the new product stock.
pub async fn restock_from_reference(
    tx: &mut Transaction<'_, Postgres>,
    product_id: Uuid,
    qty: f64,
    reference_type: &str,
    reference_id: Uuid,
    performed_by: Option<Uuid>,
) -> Result<Option<f64>, String> {
    if qty <= 0.0 {
        return Ok(None);
    }
    if reference_type.is_empty() {
        return Ok(None);
    }

    // Same lock order as `deduct`: product first, then its batches.
    sqlx::query("SELECT 1 FROM products WHERE id = $1 FOR UPDATE")
        .bind(product_id)
        .execute(&mut **tx)
        .await
        .map_err(|e| format!("Restock product lock failed: {e}"))?;

    let lanes: Vec<(Uuid, f64)> = sqlx::query_as(
        r#"
        SELECT batch_id, SUM(-quantity_change) AS qty
        FROM inventory_transactions
        WHERE reference_id = $2 AND product_id = $3 AND batch_id IS NOT NULL
          -- offline bills were filed as SALE_SYNC before migration 015
          AND (reference_type = $1 OR ($1 = 'SALE' AND reference_type = 'SALE_SYNC'))
        GROUP BY batch_id
        HAVING SUM(-quantity_change) > 0
        ORDER BY MAX(created_at) DESC
        "#,
    )
    .bind(reference_type)
    .bind(reference_id)
    .bind(product_id)
    .fetch_all(&mut **tx)
    .await
    .map_err(|e| format!("Restock lane lookup failed: {e}"))?;

    let mut remaining = qty;

    for (batch_id, lane_qty) in lanes {
        if remaining <= EPSILON {
            break;
        }
        let give = lane_qty.min(remaining);

        let on_hand: Option<f64> =
            sqlx::query_scalar("SELECT quantity_on_hand FROM inventory_batches WHERE id = $1 FOR UPDATE")
                .bind(batch_id)
                .fetch_optional(&mut **tx)
                .await
                .map_err(|e| format!("Restock lane lock failed: {e}"))?;
        let Some(on_hand) = on_hand else { continue };

        sqlx::query(
            "UPDATE inventory_batches SET quantity_on_hand = quantity_on_hand + $1 WHERE id = $2",
        )
        .bind(give)
        .bind(batch_id)
        .execute(&mut **tx)
        .await
        .map_err(|e| format!("Restock lane update failed: {e}"))?;

        sqlx::query(
            r#"
            INSERT INTO inventory_transactions
                (product_id, transaction_type, reference_type, reference_id,
                 quantity_change, quantity_before, quantity_after, batch_id, performed_by)
            VALUES ($1, 'RETURN', $2, $3, $4, $5, $6, $7, $8)
            "#,
        )
        .bind(product_id)
        .bind(reference_type)
        .bind(reference_id)
        .bind(give)
        .bind(on_hand)
        .bind(on_hand + give)
        .bind(batch_id)
        .bind(performed_by)
        .execute(&mut **tx)
        .await
        .map_err(|e| format!("Restock lane ledger insert failed: {e}"))?;

        remaining -= give;
    }

    if remaining > EPSILON {
        let on_hand: Option<f64> =
            sqlx::query_scalar("SELECT stock_quantity FROM products WHERE id = $1 FOR UPDATE")
                .bind(product_id)
                .fetch_optional(&mut **tx)
                .await
                .map_err(|e| format!("Restock product lock failed: {e}"))?;
        let Some(on_hand) = on_hand else { return Ok(None) };

        sqlx::query(
            r#"
            INSERT INTO inventory_transactions
                (product_id, transaction_type, reference_type, reference_id,
                 quantity_change, quantity_before, quantity_after, performed_by)
            VALUES ($1, 'RETURN', $2, $3, $4, $5, $6, $7)
            "#,
        )
        .bind(product_id)
        .bind(reference_type)
        .bind(reference_id)
        .bind(remaining)
        .bind(on_hand)
        .bind(on_hand + remaining)
        .bind(performed_by)
        .execute(&mut **tx)
        .await
        .map_err(|e| format!("Restock fallback ledger insert failed: {e}"))?;
    }

    let new_stock: Option<f64> =
        sqlx::query_scalar("UPDATE products SET stock_quantity = stock_quantity + $1 WHERE id = $2 RETURNING stock_quantity")
            .bind(qty)
            .bind(product_id)
            .fetch_optional(&mut **tx)
            .await
            .map_err(|e| format!("Restock product update failed: {e}"))?;

    Ok(new_stock)
}

/// Simple product-level top-up (no lane trail) used by DIRECT_RETURN sync
/// events which carry no sale reference.
pub async fn restock_product(
    tx: &mut Transaction<'_, Postgres>,
    product_id: Uuid,
    qty: f64,
    reference_type: &str,
    reference_id: Uuid,
    performed_by: Option<Uuid>,
) -> Result<Option<f64>, String> {
    let updated: Option<(String, f64)> = sqlx::query_as(
        "UPDATE products SET stock_quantity = stock_quantity + $1 WHERE id = $2 RETURNING sku, stock_quantity",
    )
    .bind(qty)
    .bind(product_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(|e| format!("Restock product error: {e}"))?;

    let Some((_sku, new_stock)) = updated else {
        return Err("Restocked product was not found".to_string());
    };

    sqlx::query(
        r#"
        INSERT INTO inventory_transactions
            (product_id, transaction_type, reference_type, reference_id,
             quantity_change, quantity_before, quantity_after, performed_by)
        VALUES ($1, 'RETURN', $2, $3, $4, $5, $6, $7)
        "#,
    )
    .bind(product_id)
    .bind(reference_type)
    .bind(reference_id)
    .bind(qty)
    .bind(new_stock - qty)
    .bind(new_stock)
    .bind(performed_by)
    .execute(&mut **tx)
    .await
    .map_err(|e| format!("Direct return ledger insert error: {e}"))?;

    Ok(Some(new_stock))
}

/// Apply a signed manual correction (count difference, damage, found stock).
///
/// Removals come out of batches too, so batch totals can never exceed the
/// product's stock; additions are product-level because their lot is unknown.
#[allow(clippy::too_many_arguments)]
pub async fn adjust(
    tx: &mut Transaction<'_, Postgres>,
    product_id: Uuid,
    delta: f64,
    transaction_type: &str,
    reference_type: &str,
    reference_id: Uuid,
    performed_by: Option<Uuid>,
    notes: Option<&str>,
) -> Result<f64, String> {
    if !delta.is_finite() || delta == 0.0 {
        return Err("Adjustment quantity must be non-zero".to_string());
    }
    if delta < 0.0 {
        let (_, stock) = deduct(
            tx, product_id, -delta, transaction_type, reference_type, reference_id,
            performed_by, Shortage::RejectAllowExpired,
        )
        .await?;
        return Ok(stock);
    }

    let stock: Option<f64> = sqlx::query_scalar(
        "UPDATE products SET stock_quantity = stock_quantity + $1 WHERE id = $2 RETURNING stock_quantity",
    )
    .bind(delta)
    .bind(product_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(|e| format!("Stock adjustment failed: {e}"))?;
    let stock = stock.ok_or_else(|| "Adjusted product was not found".to_string())?;

    sqlx::query(
        r#"
        INSERT INTO inventory_transactions
            (product_id, transaction_type, reference_type, reference_id,
             quantity_change, quantity_before, quantity_after, performed_by, notes)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
        "#,
    )
    .bind(product_id)
    .bind(transaction_type)
    .bind(reference_type)
    .bind(reference_id)
    .bind(delta)
    .bind(stock - delta)
    .bind(stock)
    .bind(performed_by)
    .bind(notes)
    .execute(&mut **tx)
    .await
    .map_err(|e| format!("Stock adjustment ledger insert failed: {e}"))?;

    Ok(stock)
}
