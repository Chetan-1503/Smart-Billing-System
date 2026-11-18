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

/// Deduct `qty` from `product_id` stock, consuming batches FEFO.
///
/// Returns `(batch_moves, new_stock)` where each batch move is
/// `(Some(batch_id), amount)` and product-level fallback is `(None, amount)`.
pub async fn deduct_fefo(
    tx: &mut Transaction<'_, Postgres>,
    product_id: Uuid,
    qty: f64,
    transaction_type: &str,
    reference_type: &str,
    reference_id: Uuid,
    performed_by: Option<Uuid>,
) -> Result<(Vec<(Option<Uuid>, f64)>, f64), String> {
    if qty <= 0.0 {
        return Err("FEFO deduction quantity must be positive".to_string());
    }

    let stock: Option<f64> =
        sqlx::query_scalar("SELECT stock_quantity FROM products WHERE id = $1 FOR UPDATE")
            .bind(product_id)
            .fetch_optional(&mut **tx)
            .await
            .map_err(|e| format!("FEFO stock lock failed: {e}"))?;
    let stock = stock.ok_or_else(|| "Product not found for FEFO deduction".to_string())?;

    if stock + EPSILON < qty {
        return Err("insufficient stock".to_string());
    }

    let batches: Vec<(Uuid, f64)> = sqlx::query_as(
        r#"
        SELECT id, quantity_on_hand FROM inventory_batches
        WHERE product_id = $1 AND quantity_on_hand > 0
        ORDER BY (expiry_date IS NULL) ASC, expiry_date ASC NULLS LAST, created_at ASC
        FOR UPDATE
        "#,
    )
    .bind(product_id)
    .fetch_all(&mut **tx)
    .await
    .map_err(|e| format!("FEFO batch lookup failed: {e}"))?;

    let mut remaining = qty;
    let mut moves: Vec<(Option<Uuid>, f64)> = Vec::new();

    for (batch_id, on_hand) in batches {
        if remaining <= EPSILON {
            break;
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
        .bind(stock)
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
/// product-level top-up when the reference left no lane trail.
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

    let lanes: Vec<(Uuid, f64)> = sqlx::query_as(
        r#"
        SELECT batch_id, -quantity_change AS qty
        FROM inventory_transactions
        WHERE reference_type = $1 AND reference_id = $2 AND product_id = $3
          AND batch_id IS NOT NULL AND quantity_change < 0
        ORDER BY created_at DESC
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