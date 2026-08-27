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

        let aggregate_type = if event.event_type == "DIRECT_RETURN" { "RETURN" } else { "SALE" };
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

        if event.event_type == "SALE_CREATED" {
            let mut tx = pool.begin().await.map_err(|e| e.to_string())?;

            let outcome = match handle_sale_created_event(&mut tx, &event.payload).await {
                Ok(outcome) => outcome,
                Err(err) => {
                    tracing::error!("Failed to process sale event {}: {}", event.event_id, err);
                    sqlx::query("UPDATE sync_events SET status = 'failed' WHERE id = $1")
                        .bind(sync_event_id)
                        .execute(pool)
                        .await
                        .map_err(|e| e.to_string())?;
                    continue;
                }
            };

            tx.commit().await.map_err(|e| e.to_string())?;

            sqlx::query("UPDATE sync_events SET status = 'processed', processed_at = now() WHERE id = $1")
                .bind(sync_event_id)
                .execute(pool)
                .await
                .map_err(|e| e.to_string())?;

            publish(state, "SALE_CREATED", serde_json::json!({
                "sale_id": outcome.sale_id,
                "bill_no": outcome.bill_no,
                "grand_total": outcome.grand_total,
                "device_id": event.device_id,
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

            processed += 1;
        } else if event.event_type == "DIRECT_RETURN" {
            let mut tx = pool.begin().await.map_err(|e| e.to_string())?;

            let outcome = match handle_direct_return_event(&mut tx, &event.payload).await {
                Ok(outcome) => outcome,
                Err(err) => {
                    tracing::error!("Failed to process direct return {}: {}", event.event_id, err);
                    sqlx::query("UPDATE sync_events SET status = 'failed' WHERE id = $1")
                        .bind(sync_event_id)
                        .execute(pool)
                        .await
                        .map_err(|e| e.to_string())?;
                    continue;
                }
            };

            tx.commit().await.map_err(|e| e.to_string())?;
            sqlx::query("UPDATE sync_events SET status = 'processed', processed_at = now() WHERE id = $1")
                .bind(sync_event_id)
                .execute(pool)
                .await
                .map_err(|e| e.to_string())?;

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

            processed += 1;
        } else {
            processed += 1;
        }
    }

    Ok(SyncIngestResult {
        accepted,
        processed,
        skipped_duplicates: skipped,
        status: "success".to_string(),
    })
}

struct DirectReturnOutcome {
    return_id: Uuid,
    product_id: Uuid,
    sku: String,
    quantity: i32,
    new_stock: i32,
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
    let quantity = payload["quantity"].as_i64().unwrap_or(0) as i32;
    if quantity <= 0 {
        return Err("DIRECT_RETURN quantity must be greater than zero".to_string());
    }

    let updated: Option<(String, i32)> = sqlx::query_as(
        "UPDATE products SET stock_quantity = stock_quantity + $1 WHERE id = $2 RETURNING sku, stock_quantity",
    )
    .bind(quantity)
    .bind(product_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(|e| format!("Restock returned product error: {e}"))?;

    let (sku, new_stock) = updated.ok_or_else(|| "Returned product was not found".to_string())?;

    sqlx::query(
        r#"
        INSERT INTO inventory_transactions
            (product_id, transaction_type, reference_type, reference_id, quantity_change, quantity_before, quantity_after)
        VALUES ($1, 'RETURN', 'DIRECT_RETURN', $2, $3, $4, $5)
        "#,
    )
    .bind(product_id)
    .bind(return_id)
    .bind(quantity)
    .bind(new_stock - quantity)
    .bind(new_stock)
    .execute(&mut **tx)
    .await
    .map_err(|e| format!("Direct return ledger insert error: {e}"))?;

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
    stock_updates: Vec<(Uuid, String, i32)>,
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
    let mut stock_updates: Vec<(Uuid, String, i32)> = Vec::new();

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
    let (method, amount) = payment_method_from_split(payment_split, grand_total);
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
            let qty = item["quantity"].as_i64().unwrap_or(1) as i32;
            let price = item["unit_price"].as_f64().unwrap_or(0.0);
            let item_disc = item["discount_amount"].as_f64().unwrap_or(0.0);
            let gst_rate = item["gst_rate"].as_f64().unwrap_or(18.0);
            let line_total = item["line_total"].as_f64().unwrap_or(price * qty as f64);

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
                let updated: Option<(Uuid, i32)> = sqlx::query_as(
                    "UPDATE products SET stock_quantity = stock_quantity - $1 WHERE sku = $2 RETURNING id, stock_quantity",
                )
                .bind(qty)
                .bind(sku)
                .fetch_optional(&mut **tx)
                .await
                .map_err(|e| format!("Deduct stock error: {}", e))?;

                if let Some((product_id, new_stock)) = updated {
                    // Ledger entry — offline bills must appear in stock history too.
                    sqlx::query(
                        r#"
                        INSERT INTO inventory_transactions
                            (product_id, transaction_type, reference_type, reference_id, quantity_change, quantity_before, quantity_after)
                        SELECT id, 'SALE', 'SALE_SYNC', $1, -$2, stock_quantity + $2, stock_quantity
                        FROM products WHERE sku = $3
                        "#,
                    )
                    .bind(sale_id)
                    .bind(qty)
                    .bind(sku)
                    .execute(&mut **tx)
                    .await
                    .map_err(|e| format!("Ledger insert error: {}", e))?;

                    stock_updates.push((product_id, sku.to_string(), new_stock));
                }
            }
        }
    }

    let (payment_method, payment_amount) = payment_method_from_split(payment_split, grand_total);

    Ok(SaleOutcome {
        sale_id,
        bill_no,
        grand_total,
        payment_method,
        payment_amount,
        stock_updates,
    })
}

fn payment_method_from_split(split: Option<&Value>, grand_total: f64) -> (String, f64) {
    let Some(split) = split else {
        return ("CASH".to_string(), grand_total);
    };

    let get = |key: &str| split[key].as_f64().unwrap_or(0.0);
    let cash = get("cash");
    let upi = get("upi");
    let card = get("card");
    let credit = get("credit");

    let paid = cash + upi + card + credit;
    let amount = if paid > 0.0 { paid } else { grand_total };

    let method = if cash > 0.0 && (upi + card + credit) > 0.0 {
        "MIXED"
    } else if upi > 0.0 {
        "UPI"
    } else if card > 0.0 {
        "CARD"
    } else if credit > 0.0 {
        "CREDIT"
    } else {
        "CASH"
    };

    (method.to_string(), amount)
}
