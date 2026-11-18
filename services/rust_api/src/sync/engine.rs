use std::sync::Arc;

use chrono::Utc;
use serde_json::Value;
use sqlx::{Postgres, Transaction};
use uuid::Uuid;

use crate::config::AppState;
use crate::realtime::publish;

use super::{SyncEvent, SyncIngestResult};

pub async fn process_sync_envelope(
    state: &Arc<AppState>,
    events: Vec<SyncEvent>,
) -> Result<SyncIngestResult, String> {
    let pool = state
        .pool
        .as_ref()
        .ok_or_else(|| "Database pool not configured".to_string())?;

let mut accepted = 0;
    let mut processed = 0;
    let mut skipped = 0;

    for event in events {
        accepted += 1;

        // Idempotency check — a globally-unique event_id is never processed twice.
        let existing: Option<(Uuid,)> = sqlx::query_as(
            "SELECT id FROM sync_events WHERE aggregate_id = $1 OR payload->>'event_id' = $1",
        )
        .bind(&event.event_id)
        .fetch_optional(pool)
        .await
        .map_err(|e| e.to_string())?;

        if existing.is_some() {
            skipped += 1;
            continue;
        }

        let sync_event_id = Uuid::new_v4();
        let occurred_dt = chrono::DateTime::parse_from_rfc3339(&event.occurred_at)
            .map(|dt| dt.with_timezone(&Utc))
            .unwrap_or_else(|_| Utc::now());

        let aggregate_type = match event.event_type.as_str() {
            "STOCK_ADJUSTED" => "INVENTORY",
            "DIRECT_RETURN" => "RETURN",
            _ => "SALE",
        };
        sqlx::query(
            r#"
            INSERT INTO sync_events (id, event_type, device_id, aggregate_type, aggregate_id, payload, occurred_at, status)
            VALUES ($1, $2, $3, $4, $5, $6, $7, 'pending')
            "#,
        )
        .bind(sync_event_id)
        .bind(&event.event_type)
        .bind(&event.device_id)
        .bind(aggregate_type)
        .bind(&event.event_id)
        .bind(&event.payload)
        .bind(occurred_dt)
        .execute(pool)
        .await
        .map_err(|e| e.to_string())?;

        if let Err(err) = process_event(state, sync_event_id, &event.event_type, &event.device_id, &event.payload).await {
            tracing::error!("Failed to process event {}: {}", event.event_id, err);
            sqlx::query(
                "UPDATE sync_events SET status = 'failed', error_detail = $2, retry_count = retry_count + 1 WHERE id = $1",
            )
            .bind(sync_event_id)
            .bind(&err)
            .execute(pool)
            .await
            .map_err(|e| e.to_string())?;
            continue;
        }

        processed += 1;
    }

    Ok(SyncIngestResult {
        accepted,
        processed,
        skipped_duplicates: skipped,
        status: "success".to_string(),
    })
}

/// Process a single sync event by type. Commits the business transaction and
/// marks the event processed on success. Reusable by the retry endpoint.
pub async fn process_event(
    state: &Arc<AppState>,
    sync_event_id: Uuid,
    event_type: &str,
    device_id: &str,
    payload: &Value,
) -> Result<(), String> {
    let pool = state
        .pool
        .as_ref()
        .ok_or_else(|| "Database pool not configured".to_string())?;

    match event_type {
        "SALE_CREATED" => {
            let outcome = {
                let mut tx = pool.begin().await.map_err(|e| e.to_string())?;
                let outcome = handle_sale_created_event(&mut tx, payload).await?;
                tx.commit().await.map_err(|e| e.to_string())?;
                outcome
            };

            publish(state, "SALE_CREATED", serde_json::json!({
                "sale_id": outcome.sale_id,
                "bill_no": outcome.bill_no,
                "grand_total": outcome.grand_total,
                "device_id": device_id,
            }));

            publish(state, "PAYMENT_RECEIVED", serde_json::json!({
                "sale_id": outcome.sale_id,
                "amount": outcome.payment_amount,
                "method": outcome.payment_method,
            }));

            for (product_id, sku, new_stock) in outcome.stock_updates {
                publish(state, "STOCK_UPDATED", serde_json::json!({
                    "product_id": product_id,
                    "sku": sku,
                    "new_stock": new_stock,
                }));
            }
        }
        "DIRECT_RETURN" => {
            let outcome = {
                let mut tx = pool.begin().await.map_err(|e| e.to_string())?;
                let outcome = handle_direct_return_event(&mut tx, payload).await?;
                tx.commit().await.map_err(|e| e.to_string())?;
                outcome
            };

            publish(state, "RETURN_CREATED", serde_json::json!({
                "return_id": outcome.return_id,
                "product_id": outcome.product_id,
                "sku": outcome.sku,
                "quantity": outcome.quantity,
            }));
            publish(state, "STOCK_UPDATED", serde_json::json!({
                "product_id": outcome.product_id,
                "sku": outcome.sku,
                "new_stock": outcome.new_stock,
            }));
        }
        "STOCK_ADJUSTED" => {
            let outcome = {
                let mut tx = pool.begin().await.map_err(|e| e.to_string())?;
                let outcome = handle_stock_adjusted_event(&mut tx, payload).await?;
                tx.commit().await.map_err(|e| e.to_string())?;
                outcome
            };

            publish(state, "STOCK_UPDATED", serde_json::json!({
                "product_id": outcome.product_id,
                "sku": outcome.sku,
                "new_stock": outcome.new_stock,
            }));
        }
        _ => {}
    }

    sqlx::query("UPDATE sync_events SET status = 'processed', processed_at = now() WHERE id = $1")
        .bind(sync_event_id)
        .execute(pool)
        .await
        .map_err(|e| e.to_string())?;

    Ok(())
}

struct StockAdjustedOutcome {
    product_id: Uuid,
    sku: String,
    new_stock: f64,
}

async fn handle_stock_adjusted_event(
    tx: &mut Transaction<'_, Postgres>,
    payload: &Value,
) -> Result<StockAdjustedOutcome, String> {
    let product_id = payload["product_id"]
        .as_str()
        .and_then(|value| Uuid::parse_str(value).ok())
        .ok_or_else(|| "STOCK_ADJUSTED is missing a valid product_id".to_string())?;
    let adjustment_qty = payload["adjustment_qty"].as_f64().unwrap_or(0.0);
    if adjustment_qty == 0.0 {
        return Err("STOCK_ADJUSTED adjustment_qty must be non-zero".to_string());
    }
    let reference_id = payload["adjustment_id"]
        .as_str()
        .and_then(|value| Uuid::parse_str(value).ok())
        .unwrap_or_else(Uuid::new_v4);
    let adjusted_by = payload["adjusted_by"]
        .as_str()
        .and_then(|value| Uuid::parse_str(value).ok());

    // The delta is applied on the server — never overwrites the live count with
    // stale values (no last-write-wins).
    let updated: Option<(String, f64)> = sqlx::query_as(
        "UPDATE products SET stock_quantity = GREATEST(0, stock_quantity + $1) WHERE id = $2 RETURNING sku, stock_quantity",
    )
    .bind(adjustment_qty)
    .bind(product_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(|e| format!("Stock adjustment update error: {e}"))?;

    let Some((sku, new_stock)) = updated else {
        return Err("Adjusted product was not found".to_string());
    };

    sqlx::query(
        r#"
        INSERT INTO inventory_transactions
            (product_id, transaction_type, reference_type, reference_id,
             quantity_change, quantity_before, quantity_after, performed_by)
        VALUES ($1, 'ADJUSTMENT', 'STOCK_ADJUSTED', $2, $3, $4, $5, $6)
        "#,
    )
    .bind(product_id)
    .bind(reference_id)
    .bind(adjustment_qty)
    .bind(new_stock - adjustment_qty)
    .bind(new_stock)
    .bind(adjusted_by)
    .execute(&mut **tx)
    .await
    .map_err(|e| format!("Stock adjustment ledger insert error: {e}"))?;

    Ok(StockAdjustedOutcome {
        product_id,
        sku,
        new_stock,
    })
}

struct DirectReturnOutcome {
    return_id: Uuid,
    product_id: Uuid,
    sku: String,
    quantity: f64,
    new_stock: f64,
}

async fn handle_direct_return_event(
    tx: &mut Transaction<'_, Postgres>,
    payload: &Value,
) -> Result<DirectReturnOutcome, String> {
    let return_id = payload["return_id"]
        .as_str()
        .and_then(|value| Uuid::parse_str(value).ok())
        .ok_or_else(|| "DIRECT_RETURN is missing a valid return_id".to_string())?;
    let product_id = payload["product_id"]
        .as_str()
        .and_then(|value| Uuid::parse_str(value).ok())
        .ok_or_else(|| "DIRECT_RETURN is missing a valid product_id".to_string())?;
let quantity = payload["quantity"].as_f64().unwrap_or(0.0);
    if quantity <= 0.0 {
        return Err("DIRECT_RETURN quantity must be greater than zero".to_string());
    }

    let sku: Option<String> = sqlx::query_scalar("SELECT sku FROM products WHERE id = $1")
        .bind(product_id)
        .fetch_optional(&mut **tx)
        .await
        .map_err(|e| format!("Direct return product lookup error: {e}"))?;

    let Some(new_stock) = crate::inventory::fefo::restock_product(
        &mut *tx, product_id, quantity, "DIRECT_RETURN", return_id, None,
    )
    .await?
    else {
        return Err("Returned product was not found".to_string());
    };

    let sku = sku.unwrap_or_else(|| "UNKNOWN".to_string());

    Ok(DirectReturnOutcome {
        return_id,
        product_id,
        sku,
        quantity,
        new_stock,
    })
}

struct SaleOutcome {
    sale_id: Uuid,
    bill_no: String,
    grand_total: f64,
    payment_method: String,
    payment_amount: f64,
    stock_updates: Vec<(Uuid, String, f64)>,
}

async fn handle_sale_created_event(
    tx: &mut Transaction<'_, Postgres>,
    payload: &Value,
) -> Result<SaleOutcome, String> {
    let bill_no = payload["bill_no"]
        .as_str()
        .unwrap_or("INV-UNK")
        .to_string();
    let device_id = payload["device_id"]
        .as_str()
        .unwrap_or("POS-UNKNOWN")
        .to_string();
    let customer_name = payload["customer_name"].as_str();
    let customer_phone = payload["customer_phone"].as_str();
    let subtotal = payload["subtotal"].as_f64().unwrap_or(0.0);
    let discount = payload["discount_amount"].as_f64().unwrap_or(0.0);
    let taxable = payload["taxable_amount"].as_f64().unwrap_or(0.0);
    let cgst = payload["cgst_amount"].as_f64().unwrap_or(0.0);
    let sgst = payload["sgst_amount"].as_f64().unwrap_or(0.0);
    let grand_total = payload["grand_total"].as_f64().unwrap_or(0.0);
    let payment_split = payload.get("payment_split");

    let sale_id = Uuid::new_v4();
    let system_user_id = Uuid::nil();
    let mut stock_updates: Vec<(Uuid, String, f64)> = Vec::new();

    sqlx::query(
        r#"
        INSERT INTO sales (
            id, bill_no, counter_id, cashier_id, customer_name, customer_phone,
            subtotal, tax_amount, discount_amount, taxable_amount, cgst_amount, sgst_amount, grand_total, payment_split
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14)
        "#,
    )
    .bind(sale_id)
    .bind(&bill_no)
    .bind(device_id)
    .bind(system_user_id)
    .bind(customer_name)
    .bind(customer_phone)
    .bind(subtotal)
    .bind(cgst + sgst)
    .bind(discount)
    .bind(taxable)
    .bind(cgst)
    .bind(sgst)
    .bind(grand_total)
    .bind(payment_split)
    .execute(&mut **tx)
    .await
    .map_err(|e| format!("Insert sales error: {}", e))?;

    // Payment record — derive the dominant tender method from the split.
    let (method, paid) = crate::common::payment::derive_payment_method(payment_split, None);
    let amount = if paid > 0.0 { paid } else { grand_total };
    let payment_no = format!("PAY-{}", Uuid::new_v4().simple().to_string().to_uppercase());
    sqlx::query(
        r#"
        INSERT INTO payments (sale_id, payment_no, amount, payment_method, status)
        VALUES ($1, $2, $3, $4, 'PAID')
        "#,
    )
    .bind(sale_id)
    .bind(&payment_no)
    .bind(amount)
    .bind(method)
    .execute(&mut **tx)
    .await
    .map_err(|e| format!("Insert payment error: {}", e))?;

    if let Some(items) = payload["items"].as_array() {
        for item in items {
            let sku = item["sku"].as_str().unwrap_or("");
            let name = item["name"].as_str().unwrap_or("Item");
            let qty = item["quantity"].as_f64().unwrap_or(1.0);
            let price = item["unit_price"].as_f64().unwrap_or(0.0);
            let item_disc = item["discount_amount"].as_f64().unwrap_or(0.0);
            let gst_rate = item["gst_rate"].as_f64().unwrap_or(18.0);
            let line_total = item["line_total"].as_f64().unwrap_or(price * qty);

            let item_id = Uuid::new_v4();

            sqlx::query(
                r#"
                INSERT INTO sale_items (id, sale_id, sku, product_name, quantity, unit_price, discount_amount, gst_rate, line_total)
                VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
                "#,
            )
            .bind(item_id)
            .bind(sale_id)
            .bind(sku)
            .bind(name)
            .bind(qty)
            .bind(price)
            .bind(item_disc)
            .bind(gst_rate)
            .bind(line_total)
            .execute(&mut **tx)
            .await
            .map_err(|e| format!("Insert sale_item error: {}", e))?;

            if !sku.is_empty() {
                // Deduct through FEFO batch lanes so synced bills respect expiry order.
                let product_id: Option<Uuid> =
                    sqlx::query_scalar("SELECT id FROM products WHERE sku = $1")
                        .bind(sku)
                        .fetch_optional(&mut **tx)
                        .await
                        .map_err(|e| format!("Product lookup error: {}", e))?;

                if let Some(product_id) = product_id {
                    let (_, new_stock) = crate::inventory::fefo::deduct_fefo(
                        &mut *tx, product_id, qty, "SALE", "SALE_SYNC", sale_id, None,
                    )
                    .await
                    .map_err(|e| format!("Deduct stock error: {e}"))?;

                    stock_updates.push((product_id, sku.to_string(), new_stock));
                }
            }
        }
    }

    let (payment_method, paid) = crate::common::payment::derive_payment_method(payment_split, None);
    let payment_amount = if paid > 0.0 { paid } else { grand_total };

    Ok(SaleOutcome {
        sale_id,
        bill_no,
        grand_total,
        payment_method,
        payment_amount,
        stock_updates,
    })
}
