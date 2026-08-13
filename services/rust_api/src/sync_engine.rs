use chrono::Utc;
use serde_json::Value;
use sqlx::{PgPool, Postgres, Transaction};
use uuid::Uuid;

use crate::models::{SyncEvent, SyncIngestResult};

pub async fn process_sync_envelope(
    pool: &PgPool,
    events: Vec<SyncEvent>,
) -> Result<SyncIngestResult, String> {
    let mut accepted = 0;
    let mut processed = 0;
    let mut skipped = 0;

    for event in events {
        accepted += 1;

        // Check deduplication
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

        // Insert into sync_events log
        sqlx::query(
            r#"
            INSERT INTO sync_events (id, event_type, device_id, aggregate_type, aggregate_id, payload, occurred_at, status)
            VALUES ($1, $2, $3, $4, $5, $6, $7, 'pending')
            "#
        )
        .bind(sync_event_id)
        .bind(&event.event_type)
        .bind(&event.device_id)
        .bind("SALE")
        .bind(&event.event_id)
        .bind(&event.payload)
        .bind(occurred_dt)
        .execute(pool)
        .await
        .map_err(|e| e.to_string())?;

        // Transactionally process SALE_CREATED payload if type matches
        if event.event_type == "SALE_CREATED" {
            let mut tx = pool.begin().await.map_err(|e| e.to_string())?;

            if let Err(err) = handle_sale_created_event(&mut tx, &event.payload).await {
                tracing::error!("Failed to process sale event {}: {}", event.event_id, err);
                // Mark sync event as failed
                sqlx::query("UPDATE sync_events SET status = 'failed' WHERE id = $1")
                    .bind(sync_event_id)
                    .execute(pool)
                    .await
                    .map_err(|e| e.to_string())?;
                continue;
            }

            tx.commit().await.map_err(|e| e.to_string())?;

            // Mark as processed
            sqlx::query("UPDATE sync_events SET status = 'processed', processed_at = now() WHERE id = $1")
                .bind(sync_event_id)
                .execute(pool)
                .await
                .map_err(|e| e.to_string())?;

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

async fn handle_sale_created_event(
    tx: &mut Transaction<'_, Postgres>,
    payload: &Value,
) -> Result<(), String> {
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

    // Insert into sales
    sqlx::query(
        r#"
        INSERT INTO sales (
            id, bill_no, counter_id, cashier_id, customer_name, customer_phone,
            subtotal, tax_amount, discount_amount, taxable_amount, cgst_amount, sgst_amount, grand_total, payment_split
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14)
        "#
    )
    .bind(sale_id)
    .bind(bill_no)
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

    // Process line items & update stock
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
                "#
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

            // Deduct stock quantity in products table
            if !sku.is_empty() {
                sqlx::query("UPDATE products SET stock_quantity = stock_quantity - $1 WHERE sku = $2")
                    .bind(qty)
                    .bind(sku)
                    .execute(&mut **tx)
                    .await
                    .map_err(|e| format!("Deduct stock error: {}", e))?;
            }
        }
    }

    Ok(())
}
