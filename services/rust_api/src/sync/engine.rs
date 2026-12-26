//! Turns events queued by offline devices into real transactions.
//!
//! Guarantees, each covered by a test in `tests/integrity.rs`:
//!   * **Exactly once** — an event and its effects commit together, keyed by
//!     the device's `event_id`. Re-sending is always safe.
//!   * **Never dropped** — the reply lists every event's outcome, so a device
//!     only forgets what the server has really stored. Failed events are
//!     retried when they are sent again.
//!   * **Never refused for being late** — an offline bill describes goods that
//!     already left the shop. Shortages and price differences are recorded and
//!     audited instead of rejecting the bill.

use std::sync::Arc;

use chrono::{DateTime, Utc};
use serde_json::{json, Value};
use sqlx::{Postgres, Transaction};
use uuid::Uuid;

use super::{EventOutcome, SyncEvent, SyncIngestResult};
use crate::billing::{insert_sale_item, payment_status, record_payments, SaleItem};
use crate::common::money::{to_paise, to_rupees};
use crate::common::payment::Tender;
use crate::config::AppState;
use crate::inventory::fefo::{self, Shortage};
use crate::realtime::publish;

type Tx<'a> = Transaction<'a, Postgres>;
type Broadcasts = Vec<(&'static str, Value)>;

/// The signed-in user a device is syncing as.
#[derive(Debug, Clone, Copy)]
pub struct Actor {
    pub user_id: Uuid,
    pub can_adjust_stock: bool,
}

pub async fn process_sync_envelope(
    state: &Arc<AppState>,
    events: Vec<SyncEvent>,
    actor: Actor,
) -> Result<SyncIngestResult, String> {
    let mut results = Vec::with_capacity(events.len());
    for event in events {
        let (status, error) = match ingest(state, &event, actor).await {
            Ok(true) => ("processed", None),
            Ok(false) => ("duplicate", None),
            Err(error) => {
                tracing::error!("Sync event {} failed: {error}", event.event_id);
                ("failed", Some(error))
            }
        };
        results.push(EventOutcome { event_id: event.event_id, status, error });
    }

    let count = |status: &str| results.iter().filter(|r| r.status == status).count();
    let failed = count("failed");
    Ok(SyncIngestResult {
        accepted: results.len(),
        processed: count("processed"),
        skipped_duplicates: count("duplicate"),
        failed,
        status: if failed == 0 { "success" } else { "partial" }.to_string(),
        results,
    })
}

/// Store the event in the inbox, then process it. `Ok(false)` = already done.
async fn ingest(state: &Arc<AppState>, event: &SyncEvent, actor: Actor) -> Result<bool, String> {
    let pool = state.pool.as_ref().ok_or("Database is not available")?;
    let occurred_at = DateTime::parse_from_rfc3339(&event.occurred_at)
        .map(|t| t.with_timezone(&Utc))
        .map_err(|_| "occurred_at must be an RFC 3339 timestamp".to_string())?;
    let aggregate_type = match event.event_type.as_str() {
        "SALE_CREATED" => "SALE",
        "DIRECT_RETURN" => "RETURN",
        _ => "INVENTORY",
    };

    // The inbox row is written on its own, so a failing event stays visible
    // (and retryable) in Sync Diagnostics.
    sqlx::query(
        r#"
        INSERT INTO sync_events (id, event_type, device_id, aggregate_type, aggregate_id, payload, occurred_at, status)
        VALUES (gen_random_uuid(), $1, $2, $3, $4, $5, $6, 'pending')
        ON CONFLICT (aggregate_id) DO NOTHING
        "#,
    )
    .bind(&event.event_type)
    .bind(&event.device_id)
    .bind(aggregate_type)
    .bind(&event.event_id)
    .bind(&event.payload)
    .bind(occurred_at)
    .execute(pool)
    .await
    .map_err(|e| e.to_string())?;

    let id: Uuid = sqlx::query_scalar("SELECT id FROM sync_events WHERE aggregate_id = $1")
        .bind(&event.event_id)
        .fetch_one(pool)
        .await
        .map_err(|e| e.to_string())?;

    process_event(state, id, actor).await
}

/// Process one inbox row. The row stays locked while its effects are applied
/// and is marked processed in the same transaction.
pub async fn process_event(state: &Arc<AppState>, id: Uuid, actor: Actor) -> Result<bool, String> {
    let pool = state.pool.as_ref().ok_or("Database is not available")?;
    let mut tx = pool.begin().await.map_err(|e| e.to_string())?;

    let (event_type, status, payload, occurred_at): (String, String, Value, DateTime<Utc>) =
        sqlx::query_as("SELECT event_type, status, payload, occurred_at FROM sync_events WHERE id = $1 FOR UPDATE")
            .bind(id)
            .fetch_one(&mut *tx)
            .await
            .map_err(|e| e.to_string())?;
    if status == "processed" {
        return Ok(false);
    }

    let outcome = match event_type.as_str() {
        "SALE_CREATED" => sale_created(&mut tx, &payload, occurred_at, actor).await,
        "DIRECT_RETURN" => direct_return(&mut tx, &payload, occurred_at, actor).await,
        "STOCK_ADJUSTED" => stock_adjusted(&mut tx, &payload, actor).await,
        "INVENTORY_SCANNED" => inventory_scanned(&mut tx, id, &payload, actor).await,
        // Informational: kept in the inbox so someone can map the barcode.
        "BARCODE_SCAN_UNKNOWN" => Ok(Vec::new()),
        other => Err(format!("Unknown event type: {other}")),
    };

    let broadcasts = match outcome {
        Ok(broadcasts) => broadcasts,
        Err(error) => {
            tx.rollback().await.map_err(|e| e.to_string())?;
            sqlx::query("UPDATE sync_events SET status = 'failed', error_detail = $2, retry_count = retry_count + 1 WHERE id = $1 AND status <> 'processed'")
                .bind(id)
                .bind(&error)
                .execute(pool)
                .await
                .map_err(|e| e.to_string())?;
            return Err(error);
        }
    };

    sqlx::query("UPDATE sync_events SET status = 'processed', processed_at = now(), error_detail = NULL WHERE id = $1")
        .bind(id)
        .execute(&mut *tx)
        .await
        .map_err(|e| e.to_string())?;
    tx.commit().await.map_err(|e| e.to_string())?;

    for (event, payload) in broadcasts {
        publish(state, event, payload);
    }
    Ok(true)
}

// ── helpers ─────────────────────────────────────────────────────────────────

fn uuid_field(payload: &Value, key: &str) -> Option<Uuid> {
    payload[key].as_str().and_then(|v| Uuid::parse_str(v).ok())
}

fn text_field<'a>(payload: &'a Value, key: &str) -> Option<&'a str> {
    payload[key].as_str().map(str::trim).filter(|v| !v.is_empty())
}

fn stock_updated(product_id: Uuid, sku: &str, new_stock: f64) -> (&'static str, Value) {
    ("STOCK_UPDATED", json!({ "product_id": product_id, "sku": sku, "new_stock": new_stock }))
}

async fn flag(tx: &mut Tx<'_>, actor: Actor, action: &str, sale_id: Uuid, detail: Value) -> Result<(), String> {
    sqlx::query(
        "INSERT INTO audit_logs (user_id, username, action, entity_type, entity_id, new_value) \
         VALUES ($1, (SELECT username FROM users WHERE id = $1), $2, 'sale', $3, $4)",
    )
    .bind(actor.user_id)
    .bind(action)
    .bind(sale_id)
    .bind(detail)
    .execute(&mut **tx)
    .await
    .map(|_| ())
    .map_err(|e| e.to_string())
}

/// The device names the user who made the entry; fall back to whoever is syncing.
async fn resolve_user(tx: &mut Tx<'_>, claimed: Option<Uuid>, actor: Actor) -> Result<Uuid, String> {
    let known: Option<Uuid> =
        sqlx::query_scalar("SELECT id FROM users WHERE id = $1 AND id <> '00000000-0000-0000-0000-000000000000'")
            .bind(claimed)
            .fetch_optional(&mut **tx)
            .await
            .map_err(|e| e.to_string())?;
    Ok(known.unwrap_or(actor.user_id))
}

/// The register shift that was running at this counter (or for this cashier)
/// when the event happened, even if it has been closed since.
async fn find_shift(
    tx: &mut Tx<'_>,
    terminal_id: Option<Uuid>,
    cashier_id: Uuid,
    at: DateTime<Utc>,
) -> Result<Option<Uuid>, String> {
    sqlx::query_scalar(
        r#"
        SELECT id FROM register_sessions
        WHERE (cashier_id = $1 OR terminal_id = $2)
          AND opened_at <= $3 AND (closed_at IS NULL OR closed_at >= $3)
        ORDER BY (cashier_id = $1) DESC, opened_at DESC
        LIMIT 1
        "#,
    )
    .bind(cashier_id)
    .bind(terminal_id)
    .bind(at)
    .fetch_optional(&mut **tx)
    .await
    .map_err(|e| e.to_string())
}

/// New counters enrol themselves the first time they sync.
async fn resolve_terminal(tx: &mut Tx<'_>, code: &str) -> Result<Option<Uuid>, String> {
    sqlx::query_scalar(
        r#"
        INSERT INTO terminals (store_id, code, name, terminal_type, last_seen_at)
        SELECT id, $1, $1, 'POS', now() FROM stores WHERE is_active ORDER BY created_at LIMIT 1
        ON CONFLICT (code) DO UPDATE SET last_seen_at = now()
        RETURNING id
        "#,
    )
    .bind(code)
    .fetch_optional(&mut **tx)
    .await
    .map_err(|e| e.to_string())
}

// ── event handlers ──────────────────────────────────────────────────────────

async fn sale_created(tx: &mut Tx<'_>, payload: &Value, at: DateTime<Utc>, actor: Actor) -> Result<Broadcasts, String> {
    let printed_bill_no = text_field(payload, "bill_no").ok_or("Bill has no number")?;
    let counter = text_field(payload, "device_id").unwrap_or("POS-UNKNOWN");
    let items = payload["items"].as_array().filter(|i| !i.is_empty()).ok_or("Bill has no items")?;
    let money = |key: &str| to_paise(payload[key].as_f64().unwrap_or(0.0));

    let grand_total = money("grand_total");
    let tender = Tender::resolve(payload.get("payment_split"), text_field(payload, "payment_method"), grand_total)?;
    let customer_id = uuid_field(payload, "customer_id");
    let cashier_id = resolve_user(tx, uuid_field(payload, "cashier_id"), actor).await?;
    let terminal_id = resolve_terminal(tx, counter).await?;
    let shift_id = find_shift(tx, terminal_id, cashier_id, at).await?;
    let sale_id = Uuid::new_v4();

    // A clashing number (two counters set up with the same code) must not cost
    // the shop a bill: keep it under a distinguishable number and flag it.
    let taken: bool = sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM sales WHERE bill_no = $1)")
        .bind(printed_bill_no)
        .fetch_one(&mut **tx)
        .await
        .map_err(|e| e.to_string())?;
    let bill_no = if taken {
        format!("{printed_bill_no}-{}", &sale_id.simple().to_string()[..4].to_uppercase())
    } else {
        printed_bill_no.to_string()
    };

    sqlx::query(
        r#"
        INSERT INTO sales (id, bill_no, counter_id, cashier_id, customer_id, customer_name, customer_phone,
                           subtotal, tax_amount, discount_amount, taxable_amount, cgst_amount, sgst_amount,
                           grand_total, payment_split, payment_status, terminal_id, register_session_id, created_at)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17, $18, $19)
        "#,
    )
    .bind(sale_id)
    .bind(&bill_no)
    .bind(counter)
    .bind(cashier_id)
    .bind(customer_id)
    .bind(text_field(payload, "customer_name"))
    .bind(text_field(payload, "customer_phone"))
    .bind(to_rupees(money("subtotal")))
    .bind(to_rupees(money("cgst_amount") + money("sgst_amount")))
    .bind(to_rupees(money("discount_amount")))
    .bind(to_rupees(money("taxable_amount")))
    .bind(to_rupees(money("cgst_amount")))
    .bind(to_rupees(money("sgst_amount")))
    .bind(to_rupees(grand_total))
    .bind(tender.to_json())
    .bind(payment_status(&tender))
    .bind(terminal_id)
    .bind(shift_id)
    .bind(at)
    .execute(&mut **tx)
    .await
    .map_err(|e| format!("Saving bill failed: {e}"))?;

    let mut broadcasts: Broadcasts = vec![(
        "SALE_CREATED",
        json!({ "sale_id": sale_id, "bill_no": bill_no, "grand_total": to_rupees(grand_total),
                "counter_id": counter, "method": tender.label() }),
    )];
    let mut line_sum = 0;

    // Same product order as live billing, so the two can never deadlock.
    let mut ordered: Vec<&Value> = items.iter().collect();
    let mut catalog = Vec::with_capacity(ordered.len());
    for item in ordered.drain(..) {
        let sku = text_field(item, "sku").ok_or("Bill line has no SKU")?;
        let product: Option<(Uuid, f64)> =
            sqlx::query_as("SELECT id, COALESCE(selling_price, mrp) FROM products WHERE sku = $1")
                .bind(sku)
                .fetch_optional(&mut **tx)
                .await
                .map_err(|e| e.to_string())?;
        catalog.push((product, sku, item));
    }
    catalog.sort_by_key(|(product, ..)| product.map(|p| p.0));

    for (product, sku, item) in catalog {
        let quantity = item["quantity"].as_f64().filter(|q| *q > 0.0).ok_or("Bill line has no quantity")?;
        let unit_price = item["unit_price"].as_f64().ok_or("Bill line has no price")?;
        let line_total = to_paise(item["line_total"].as_f64().unwrap_or(unit_price * quantity));
        line_sum += line_total;

        if let Some((product_id, catalog_price)) = product {
            let (_, new_stock) = fefo::deduct(
                tx, product_id, quantity, "SALE", "SALE", sale_id, Some(cashier_id), Shortage::Record,
            )
            .await?;
            if new_stock < 0.0 {
                flag(tx, actor, "STOCK_SHORTFALL", sale_id,
                     json!({ "bill_no": bill_no, "sku": sku, "stock_now": new_stock })).await?;
            }
            if to_paise(catalog_price) != to_paise(unit_price) {
                flag(tx, actor, "PRICE_MISMATCH", sale_id,
                     json!({ "bill_no": bill_no, "sku": sku, "billed": unit_price, "catalog": catalog_price })).await?;
            }
            broadcasts.push(stock_updated(product_id, sku, new_stock));
        } else {
            flag(tx, actor, "UNKNOWN_PRODUCT_SOLD", sale_id, json!({ "bill_no": bill_no, "sku": sku })).await?;
        }

        insert_sale_item(tx, &SaleItem {
            id: Uuid::new_v4(),
            sale_id,
            product_id: product.map(|p| p.0),
            sku: sku.to_string(),
            product_name: text_field(item, "name").unwrap_or(sku).to_string(),
            quantity,
            unit_price,
            discount_amount: item["discount_amount"].as_f64().unwrap_or(0.0),
            gst_rate: item["gst_rate"].as_f64().unwrap_or(0.0),
            line_total: to_rupees(line_total),
        })
        .await
        .map_err(|e| format!("Saving bill line failed: {e}"))?;
    }

    if taken {
        flag(tx, actor, "BILL_NUMBER_CLASH", sale_id, json!({ "printed": printed_bill_no, "stored": bill_no })).await?;
    }
    if line_sum != grand_total || tender.total() != grand_total {
        flag(tx, actor, "BILL_TOTAL_MISMATCH", sale_id, json!({
            "bill_no": bill_no, "lines": to_rupees(line_sum),
            "paid": to_rupees(tender.total()), "printed": to_rupees(grand_total),
        }))
        .await?;
    }

    let over_limit = record_payments(tx, sale_id, customer_id, &tender, Some(cashier_id), terminal_id, at)
        .await
        .map_err(|e| e.to_string())?;
    if let Some(balance) = over_limit {
        flag(tx, actor, "CREDIT_LIMIT_EXCEEDED", sale_id, json!({ "bill_no": bill_no, "balance": balance })).await?;
    }

    Ok(broadcasts)
}

/// A return at the counter without the original bill.
async fn direct_return(tx: &mut Tx<'_>, payload: &Value, at: DateTime<Utc>, actor: Actor) -> Result<Broadcasts, String> {
    let return_id = uuid_field(payload, "return_id").ok_or("Return has no id")?;
    let product_id = uuid_field(payload, "product_id").ok_or("Return has no product")?;
    let quantity = payload["quantity"].as_f64().filter(|q| *q > 0.0).ok_or("Return quantity must be positive")?;
    let user = resolve_user(tx, uuid_field(payload, "cashier_id"), actor).await?;
    let reason = text_field(payload, "reason").unwrap_or("Counter return without bill");

    let new_stock =
        fefo::adjust(tx, product_id, quantity, "RETURN", "DIRECT_RETURN", return_id, Some(user), Some(reason)).await?;

    // Money handed back leaves the drawer, so the shift must expect less cash.
    let refund = to_paise(payload["refund_amount"].as_f64().unwrap_or(0.0));
    if refund > 0 && text_field(payload, "refund_method").unwrap_or("CASH") == "CASH" {
        if let Some(shift) = find_shift(tx, None, user, at).await? {
            sqlx::query(
                "INSERT INTO cash_movements (session_id, movement_type, amount, reference_type, reference_id, note, created_by, created_at) \
                 VALUES ($1, 'REFUND', $2::float8::numeric, 'DIRECT_RETURN', $3, $4, $5, $6)",
            )
            .bind(shift)
            .bind(to_rupees(refund))
            .bind(return_id)
            .bind(reason)
            .bind(user)
            .bind(at)
            .execute(&mut **tx)
            .await
            .map_err(|e| e.to_string())?;
        }
    }

    Ok(vec![
        ("RETURN_CREATED", json!({ "return_id": return_id, "product_id": product_id, "quantity": quantity })),
        stock_updated(product_id, text_field(payload, "sku").unwrap_or_default(), new_stock),
    ])
}

/// A signed correction from a stock audit. It carries the *difference*, never
/// the count itself, so audits and sales can overlap safely.
async fn stock_adjusted(tx: &mut Tx<'_>, payload: &Value, actor: Actor) -> Result<Broadcasts, String> {
    if !actor.can_adjust_stock {
        return Err("Missing permission: STOCK_ADJUST".into());
    }
    let product_id = uuid_field(payload, "product_id").ok_or("Adjustment has no product")?;
    let delta = payload["adjustment_qty"].as_f64().ok_or("Adjustment has no quantity")?;
    let reference = uuid_field(payload, "adjustment_id").unwrap_or_else(Uuid::new_v4);
    let user = resolve_user(tx, uuid_field(payload, "adjusted_by"), actor).await?;

    let new_stock = fefo::adjust(
        tx, product_id, delta, "ADJUSTMENT", "STOCK_ADJUSTED", reference, Some(user), text_field(payload, "reason"),
    )
    .await?;
    Ok(vec![stock_updated(product_id, "", new_stock)])
}

/// Goods scanned into the store room.
async fn inventory_scanned(tx: &mut Tx<'_>, event_id: Uuid, payload: &Value, actor: Actor) -> Result<Broadcasts, String> {
    if !actor.can_adjust_stock {
        return Err("Missing permission: STOCK_ADJUST".into());
    }
    let sku = text_field(payload, "sku").ok_or("Scan has no SKU")?;
    let quantity = payload["quantity"].as_f64().ok_or("Scan has no quantity")?;
    let product_id: Uuid = sqlx::query_scalar("SELECT id FROM products WHERE sku = $1")
        .bind(sku)
        .fetch_optional(&mut **tx)
        .await
        .map_err(|e| e.to_string())?
        .ok_or_else(|| format!("Unknown product: {sku}"))?;

    let new_stock = fefo::adjust(
        tx, product_id, quantity, "ADJUSTMENT", "SCAN", event_id, Some(actor.user_id), Some("Scanned in store room"),
    )
    .await?;
    Ok(vec![stock_updated(product_id, sku, new_stock)])
}
