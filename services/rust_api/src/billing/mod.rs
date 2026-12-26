use std::sync::Arc;

use axum::{
    extract::{Path, Query, State},
    routing::{get, post},
    Json, Router,
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;

use crate::common::errors::{require_pool, AppError};
use crate::common::response::ApiResponse;
use crate::common::money::{self, to_paise, to_rupees};
use crate::common::payment::Tender;
use crate::common::period::push_period;
use crate::config::AppState;
use crate::inventory::fefo;
use crate::middleware::auth_guard::AuthUser;
use crate::realtime::publish;

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/sales", get(list_sales).post(create_sale))
        .route("/sales/{id}", get(get_sale))
        .route("/sales/{id}/cancel", post(cancel_sale))
}

#[derive(Debug, Serialize, FromRow)]
pub struct Sale {
    pub id: Uuid,
    pub bill_no: String,
    pub counter_id: String,
    pub cashier_id: Uuid,
    pub customer_name: Option<String>,
    pub customer_phone: Option<String>,
    pub customer_id: Option<Uuid>,
    pub subtotal: f64,
    pub tax_amount: f64,
    pub discount_amount: f64,
    pub grand_total: f64,
    pub payment_method: Option<String>,
    pub payment_status: String,
    pub return_status: String,
    pub created_at: DateTime<Utc>,
}

/// One method, or `MIXED` when the bill was split across several.
const SALE_COLUMNS: &str = "s.id, s.bill_no, s.counter_id, s.cashier_id, s.customer_name, s.customer_phone, s.customer_id, \
    s.subtotal, s.tax_amount, s.discount_amount, s.grand_total, \
    (SELECT CASE WHEN COUNT(*) > 1 THEN 'MIXED' ELSE MIN(p.payment_method) END FROM payments p WHERE p.sale_id = s.id) AS payment_method, \
    s.payment_status, s.return_status, s.created_at";

#[derive(Debug, Serialize)]
pub struct SaleResponse {
    pub sale: Sale,
    pub items: Vec<SaleItem>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct SaleItem {
    pub id: Uuid,
    pub sale_id: Uuid,
    pub product_id: Option<Uuid>,
    pub sku: String,
    pub product_name: String,
    pub quantity: f64,
    pub unit_price: f64,
    pub discount_amount: f64,
    pub gst_rate: f64,
    pub line_total: f64,
}

#[derive(Debug, Deserialize)]
pub struct CreateSaleRequest {
    pub bill_no: String,
    pub counter_id: String,
    pub customer_name: Option<String>,
    pub customer_phone: Option<String>,
    pub customer_id: Option<Uuid>,
    pub discount_amount: Option<f64>,
    pub payment_method: Option<String>,
    pub payment_split: Option<serde_json::Value>,
    pub register_session_id: Option<Uuid>,
    pub terminal_code: Option<String>,
    pub items: Vec<CreateSaleItem>,
}

#[derive(Debug, Deserialize)]
pub struct CreateSaleItem {
    pub sku: String,
    pub product_name: String,
    pub quantity: f64,
    /// Price the cashier saw. The catalog price is always charged; a mismatch
    /// is rejected so nobody bills from a stale (or edited) screen.
    pub unit_price: f64,
    pub discount_amount: Option<f64>,
}

#[derive(Debug, Deserialize)]
pub struct ListSalesParams {
    pub limit: Option<i64>,
    pub from: Option<String>,
    pub to: Option<String>,
    pub payment_method: Option<String>,
    pub cashier_id: Option<String>,
    pub search: Option<String>,
}

pub async fn list_sales(
    State(state): State<Arc<AppState>>,
    Query(params): Query<ListSalesParams>,
) -> Result<Json<ApiResponse<Vec<Sale>>>, AppError> {
    let pool = require_pool(&state.pool)?;

    let limit = params.limit.unwrap_or(200).clamp(1, 1000);

    let mut qb = sqlx::QueryBuilder::new(
        format!("SELECT {SALE_COLUMNS} FROM sales s WHERE 1 = 1"),
    );

    push_period(&mut qb, "s.created_at", params.from.as_deref(), params.to.as_deref())?;
    if let Some(ref pm) = params.payment_method {
        qb.push(" AND EXISTS (SELECT 1 FROM payments p WHERE p.sale_id = s.id AND upper(p.payment_method) = upper(")
            .push_bind(pm.as_str())
            .push("))");
    }
    if let Some(ref cid) = params.cashier_id {
        qb.push(" AND s.cashier_id = ")
            .push_bind(uuid::Uuid::parse_str(cid).map_err(|_| AppError::BadRequest("Invalid cashier_id".into()))?);
    }
    if let Some(ref q) = params.search {
        let pat = format!("%{}%", q);
        qb.push(" AND (s.bill_no ILIKE ")
            .push_bind(pat.clone())
            .push(" OR s.customer_phone ILIKE ")
            .push_bind(pat.clone())
            .push(" OR s.customer_name ILIKE ")
            .push_bind(pat)
            .push(")");
    }

    qb.push(" ORDER BY s.created_at DESC LIMIT ").push_bind(limit);

    let sales = qb.build_query_as::<Sale>().fetch_all(pool).await?;
    Ok(ApiResponse::list(sales))
}

pub async fn get_sale(
    State(state): State<Arc<AppState>>,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<SaleResponse>>, AppError> {
    let pool = require_pool(&state.pool)?;

    let sale = sqlx::query_as::<_, Sale>(
        &format!("SELECT {SALE_COLUMNS} FROM sales s WHERE s.id = $1"),
    )
    .bind(id)
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| AppError::NotFound("Sale not found".to_string()))?;

    let items = sqlx::query_as::<_, SaleItem>(
        "SELECT id, sale_id, product_id, sku, product_name, quantity, unit_price, discount_amount, gst_rate, line_total FROM sale_items WHERE sale_id = $1",
    )
    .bind(id)
    .fetch_all(pool)
    .await?;

    Ok(ApiResponse::ok(SaleResponse { sale, items }))
}

struct PricedItem {
    product_id: Uuid,
    sku: String,
    name: String,
    quantity: f64,
    unit_price: f64,
    gst_rate: f64,
    line: money::Line,
}

/// Look every item up in the catalog and work out the bill on the server.
async fn price_items(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    req: &CreateSaleRequest,
) -> Result<Vec<PricedItem>, AppError> {
    let mut items = Vec::with_capacity(req.items.len());
    for item in &req.items {
        if !item.quantity.is_finite() || item.quantity <= 0.0 {
            return Err(AppError::BadRequest(format!("Quantity for {} must be positive", item.sku)));
        }
        let (product_id, name, price, gst_rate, is_weighted): (Uuid, String, f64, f64, bool) = sqlx::query_as(
            "SELECT id, name, COALESCE(selling_price, mrp), gst_rate, is_weighted FROM products WHERE sku = $1 AND is_active = TRUE",
        )
        .bind(&item.sku)
        .fetch_optional(&mut **tx)
        .await?
        .ok_or_else(|| AppError::NotFound(format!("Unknown product: {}", item.sku)))?;

        if to_paise(item.unit_price) != to_paise(price) {
            return Err(AppError::Conflict(format!(
                "Price of {name} is now ₹{price:.2} — refresh the catalog and try again"
            )));
        }
        if !is_weighted && item.quantity.fract() != 0.0 {
            return Err(AppError::BadRequest(format!("{name} is sold in whole units")));
        }
        let discount = to_paise(item.discount_amount.unwrap_or(0.0));
        let line = money::price_line(item.quantity, price, discount, gst_rate);
        if discount < 0 || discount > line.gross {
            return Err(AppError::BadRequest(format!("Invalid discount on {name}")));
        }
        items.push(PricedItem { product_id, sku: item.sku.clone(), name, quantity: item.quantity, unit_price: price, gst_rate, line });
    }

    // A discount on the whole bill lowers the taxable value of every line.
    let bill_discount = to_paise(req.discount_amount.unwrap_or(0.0));
    let nets: Vec<i64> = items.iter().map(|i| i.line.net).collect();
    if bill_discount < 0 || bill_discount > nets.iter().sum() {
        return Err(AppError::BadRequest("Invalid bill discount".into()));
    }
    for (item, share) in items.iter_mut().zip(money::spread_discount(&nets, bill_discount)) {
        item.line = money::price_line(item.quantity, item.unit_price, item.line.discount + share, item.gst_rate);
    }

    // Always lock products in the same order: two tills selling the same
    // basket in a different sequence would otherwise deadlock.
    items.sort_by_key(|i| i.product_id);
    Ok(items)
}

/// Create a bill. Everything below happens in one transaction: either the
/// bill, its stock movements, payments, ledger and audit rows all exist, or
/// none of them do.
pub async fn create_sale(
    State(state): State<Arc<AppState>>,
    auth: AuthUser,
    Json(req): Json<CreateSaleRequest>,
) -> Result<Json<ApiResponse<SaleResponse>>, AppError> {
    let pool = require_pool(&state.pool)?;
    let cashier_id = auth.user_id()?;

    if req.items.is_empty() {
        return Err(AppError::BadRequest("Sale must contain at least one item".to_string()));
    }

    let mut tx = pool.begin().await?;

    let duplicate: bool = sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM sales WHERE bill_no = $1)")
        .bind(&req.bill_no)
        .fetch_one(&mut *tx)
        .await?;
    if duplicate {
        return Err(AppError::Conflict(format!("Bill {} already exists", req.bill_no)));
    }

    let terminal_id: Option<Uuid> = match req.terminal_code.as_deref() {
        Some(code) => sqlx::query_scalar("SELECT id FROM terminals WHERE code = $1 AND is_active = TRUE")
            .bind(code)
            .fetch_optional(&mut *tx)
            .await?,
        None => None,
    };

    // A closed shift is a settled cash count, so bills attach to open ones
    // only. FOR SHARE keeps the shift open until this bill commits.
    let register_session_id: Option<Uuid> = match req.register_session_id {
        Some(id) => {
            let status: Option<String> =
                sqlx::query_scalar("SELECT status FROM register_sessions WHERE id = $1 FOR SHARE")
                    .bind(id)
                    .fetch_optional(&mut *tx)
                    .await?;
            match status.as_deref() {
                Some("OPEN") => Some(id),
                Some(_) => return Err(AppError::Conflict("This register shift is already closed".into())),
                None => return Err(AppError::NotFound("Register session not found".to_string())),
            }
        }
        None => {
            sqlx::query_scalar(
                "SELECT id FROM register_sessions WHERE cashier_id = $1 AND status = 'OPEN' ORDER BY opened_at DESC LIMIT 1 FOR SHARE",
            )
            .bind(cashier_id)
            .fetch_optional(&mut *tx)
            .await?
        }
    };

    let items = price_items(&mut tx, &req).await?;
    let sum = |f: fn(&money::Line) -> i64| items.iter().map(|i| f(&i.line)).sum::<i64>();
    let (subtotal, discount, taxable) = (sum(|l| l.gross), sum(|l| l.discount), sum(|l| l.taxable));
    let (cgst, sgst, grand_total) = (sum(|l| l.cgst), sum(|l| l.sgst), sum(|l| l.net));

    let tender = Tender::resolve(req.payment_split.as_ref(), req.payment_method.as_deref(), grand_total)
        .map_err(AppError::BadRequest)?;
    if tender.total() != grand_total {
        return Err(AppError::BadRequest(format!(
            "Payments add up to ₹{:.2} but the bill is ₹{:.2}",
            to_rupees(tender.total()),
            to_rupees(grand_total)
        )));
    }
    if tender.credit > 0 && req.customer_id.is_none() {
        return Err(AppError::BadRequest("Select a customer to sell on credit".into()));
    }

    let sale_id = Uuid::new_v4();
    let created_at: DateTime<Utc> = sqlx::query_scalar(
        r#"
        INSERT INTO sales (id, bill_no, counter_id, cashier_id, customer_name, customer_phone, customer_id,
                           subtotal, discount_amount, taxable_amount, cgst_amount, sgst_amount, tax_amount,
                           grand_total, terminal_id, register_session_id, payment_split, payment_status)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17, $18)
        RETURNING created_at
        "#,
    )
    .bind(sale_id)
    .bind(&req.bill_no)
    .bind(&req.counter_id)
    .bind(cashier_id)
    .bind(&req.customer_name)
    .bind(&req.customer_phone)
    .bind(req.customer_id)
    .bind(to_rupees(subtotal))
    .bind(to_rupees(discount))
    .bind(to_rupees(taxable))
    .bind(to_rupees(cgst))
    .bind(to_rupees(sgst))
    .bind(to_rupees(cgst + sgst))
    .bind(to_rupees(grand_total))
    .bind(terminal_id)
    .bind(register_session_id)
    .bind(tender.to_json())
    .bind(payment_status(&tender))
    .fetch_one(&mut *tx)
    .await?;

    let mut sold: Vec<SaleItem> = Vec::with_capacity(items.len());
    let mut stock_updates: Vec<(Uuid, String, f64)> = Vec::with_capacity(items.len());

    for item in &items {
        let (_, new_stock) = fefo::deduct_fefo(
            &mut tx, item.product_id, item.quantity, "SALE", "SALE", sale_id, Some(cashier_id),
        )
        .await
        .map_err(|e| {
            if e.contains("insufficient stock") {
                AppError::Conflict(format!("{}: {e}", item.name))
            } else {
                AppError::Internal(e)
            }
        })?;

        let row = SaleItem {
            id: Uuid::new_v4(),
            sale_id,
            product_id: Some(item.product_id),
            sku: item.sku.clone(),
            product_name: item.name.clone(),
            quantity: item.quantity,
            unit_price: item.unit_price,
            discount_amount: to_rupees(item.line.discount),
            gst_rate: item.gst_rate,
            line_total: to_rupees(item.line.net),
        };
        insert_sale_item(&mut tx, &row).await?;
        sold.push(row);
        stock_updates.push((item.product_id, item.sku.clone(), new_stock));
    }

    let over_limit = record_payments(&mut tx, sale_id, req.customer_id, &tender, Some(cashier_id), terminal_id, created_at).await?;
    if let Some(balance) = over_limit {
        return Err(AppError::Conflict(format!(
            "Credit limit reached: this bill would take the balance to ₹{balance:.2}"
        )));
    }

    sqlx::query(
        "INSERT INTO audit_logs (user_id, username, action, entity_type, entity_id, new_value) \
         VALUES ($1, (SELECT username FROM users WHERE id = $1), 'SALE_CREATED', 'sale', $2, $3)",
    )
    .bind(cashier_id)
    .bind(sale_id)
    .bind(serde_json::json!({ "bill_no": req.bill_no, "grand_total": to_rupees(grand_total) }))
    .execute(&mut *tx)
    .await?;

    tx.commit().await?;

    publish(&state, "SALE_CREATED", serde_json::json!({
        "sale_id": sale_id,
        "bill_no": req.bill_no,
        "grand_total": to_rupees(grand_total),
        "counter_id": req.counter_id,
        "method": tender.label(),
    }));
    for (product_id, sku, new_stock) in stock_updates {
        publish(&state, "STOCK_UPDATED", serde_json::json!({
            "product_id": product_id, "sku": sku, "new_stock": new_stock,
        }));
    }

    let sale = Sale {
        id: sale_id,
        bill_no: req.bill_no,
        counter_id: req.counter_id,
        cashier_id,
        customer_name: req.customer_name,
        customer_phone: req.customer_phone,
        customer_id: req.customer_id,
        subtotal: to_rupees(subtotal),
        tax_amount: to_rupees(cgst + sgst),
        discount_amount: to_rupees(discount),
        grand_total: to_rupees(grand_total),
        payment_method: Some(tender.label().to_string()),
        payment_status: payment_status(&tender).to_string(),
        return_status: "NONE".to_string(),
        created_at,
    };

    Ok(ApiResponse::ok_with_message(SaleResponse { sale, items: sold }, "Sale completed"))
}

pub fn payment_status(tender: &Tender) -> &'static str {
    match (tender.credit, tender.total() - tender.credit) {
        (0, _) => "PAID",
        (_, 0) => "CREDIT",
        _ => "PARTIAL",
    }
}

/// Insert a sold line. Its cost is taken from the batches just deducted, so
/// call this *after* the stock movement.
pub async fn insert_sale_item(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    item: &SaleItem,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        r#"
        INSERT INTO sale_items (id, sale_id, product_id, sku, product_name, quantity, unit_price,
                                discount_amount, gst_rate, line_total, unit_cost)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10,
            COALESCE(
                (SELECT SUM(it.quantity_change * COALESCE(b.cost_price, p.cost_price)) / NULLIF(SUM(it.quantity_change), 0)
                 FROM inventory_transactions it
                 JOIN products p ON p.id = it.product_id
                 LEFT JOIN inventory_batches b ON b.id = it.batch_id
                 WHERE it.reference_type = 'SALE' AND it.reference_id = $2 AND it.product_id = $3),
                (SELECT cost_price FROM products WHERE id = $3)))
        "#,
    )
    .bind(item.id)
    .bind(item.sale_id)
    .bind(item.product_id)
    .bind(&item.sku)
    .bind(&item.product_name)
    .bind(item.quantity)
    .bind(item.unit_price)
    .bind(item.discount_amount)
    .bind(item.gst_rate)
    .bind(item.line_total)
    .execute(&mut **tx)
    .await
    .map(|_| ())
}

/// One payment row per tender leg; the credit part goes on the customer's tab.
/// Returns the new balance if it is over the customer's limit. The caller
/// decides: a live till refuses the bill, an uploaded one is only flagged.
pub async fn record_payments(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    sale_id: Uuid,
    customer_id: Option<Uuid>,
    tender: &Tender,
    received_by: Option<Uuid>,
    terminal_id: Option<Uuid>,
    at: DateTime<Utc>,
) -> Result<Option<f64>, AppError> {
    for (method, amount) in tender.legs() {
        sqlx::query(
            r#"
            INSERT INTO payments (sale_id, payment_no, amount, payment_method, status, received_by, terminal_id, created_at)
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
            "#,
        )
        .bind(sale_id)
        .bind(format!("PAY-{}", Uuid::new_v4().simple().to_string().to_uppercase()))
        .bind(to_rupees(amount))
        .bind(method)
        .bind(if method == "CREDIT" { "PENDING" } else { "PAID" })
        .bind(received_by)
        .bind(terminal_id)
        .bind(at)
        .execute(&mut **tx)
        .await?;
    }

    if tender.credit > 0 {
        if let Some(customer_id) = customer_id {
            let credit = to_rupees(tender.credit);
            let (balance, limit): (f64, Option<f64>) = sqlx::query_as(
                "UPDATE customers SET balance = balance + $1::float8::numeric, updated_at = now() WHERE id = $2 RETURNING balance::float8, credit_limit::float8",
            )
            .bind(credit)
            .bind(customer_id)
            .fetch_optional(&mut **tx)
            .await?
            .ok_or_else(|| AppError::NotFound("Customer not found".to_string()))?;
            post_customer_entry(tx, customer_id, "SALE", credit, balance, "SALE", sale_id, received_by).await?;
            if limit.is_some_and(|limit| to_paise(balance) > to_paise(limit)) {
                return Ok(Some(balance));
            }
        }
    }
    Ok(None)
}

#[allow(clippy::too_many_arguments)]
pub async fn post_customer_entry(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    customer_id: Uuid,
    kind: &str,
    amount: f64,
    balance_after: f64,
    reference_type: &str,
    reference_id: Uuid,
    created_by: Option<Uuid>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO customer_transactions (customer_id, transaction_type, amount, balance_after, reference_type, reference_id, created_by) \
         VALUES ($1, $2, $3, $4, $5, $6, $7)",
    )
    .bind(customer_id)
    .bind(kind)
    .bind(amount)
    .bind(balance_after)
    .bind(reference_type)
    .bind(reference_id)
    .bind(created_by)
    .execute(&mut **tx)
    .await
    .map(|_| ())
}

/// Cancel a whole bill: goods go back to their batches, payments are marked
/// refunded and any credit is taken off the customer's tab.
pub async fn cancel_sale(
    State(state): State<Arc<AppState>>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<serde_json::Value>>, AppError> {
    let pool = require_pool(&state.pool)?;
    let user = auth.user_id()?;
    let mut tx = pool.begin().await?;

    // The row lock makes a double click harmless.
    let (bill_no, status, returned, customer_id, split): (String, String, String, Option<Uuid>, Option<serde_json::Value>) =
        sqlx::query_as(
            "SELECT bill_no, payment_status, return_status, customer_id, payment_split FROM sales WHERE id = $1 FOR UPDATE",
        )
        .bind(id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(|| AppError::NotFound("Sale not found".to_string()))?;
    if status == "REFUNDED" {
        return Err(AppError::Conflict(format!("Bill {bill_no} is already cancelled")));
    }
    if returned != "NONE" {
        return Err(AppError::Conflict(format!("Bill {bill_no} has returns — return the remaining items instead")));
    }

    let lines: Vec<(Uuid, f64)> = sqlx::query_as(
        r#"
        SELECT p.id, SUM(si.quantity)
        FROM sale_items si JOIN products p ON p.id = si.product_id OR (si.product_id IS NULL AND p.sku = si.sku)
        WHERE si.sale_id = $1 GROUP BY p.id ORDER BY p.id
        "#,
    )
    .bind(id)
    .fetch_all(&mut *tx)
    .await?;

    let mut stock_updates = Vec::with_capacity(lines.len());
    for (product_id, quantity) in &lines {
        let stock = fefo::restock_from_reference(&mut tx, *product_id, *quantity, "SALE", id, Some(user))
            .await
            .map_err(AppError::Internal)?;
        stock_updates.push((*product_id, stock));
    }

    let credit = split.as_ref().and_then(|s| s["credit"].as_f64()).unwrap_or(0.0);
    if let (Some(customer_id), true) = (customer_id, credit > 0.0) {
        let balance: f64 = sqlx::query_scalar(
            "UPDATE customers SET balance = balance - $1::float8::numeric, updated_at = now() WHERE id = $2 RETURNING balance::float8",
        )
        .bind(credit)
        .bind(customer_id)
        .fetch_one(&mut *tx)
        .await?;
        post_customer_entry(&mut tx, customer_id, "CANCEL", -credit, balance, "SALE", id, Some(user)).await?;
    }

    sqlx::query("UPDATE payments SET status = 'REFUNDED' WHERE sale_id = $1")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    sqlx::query("UPDATE sales SET payment_status = 'REFUNDED', return_status = 'FULL', updated_at = now() WHERE id = $1")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    sqlx::query(
        "INSERT INTO audit_logs (user_id, username, action, entity_type, entity_id, new_value) \
         VALUES ($1, (SELECT username FROM users WHERE id = $1), 'SALE_CANCELLED', 'sale', $2, $3)",
    )
    .bind(user)
    .bind(id)
    .bind(serde_json::json!({ "bill_no": bill_no }))
    .execute(&mut *tx)
    .await?;

    tx.commit().await?;

    publish(&state, "SALE_CANCELLED", serde_json::json!({ "sale_id": id, "bill_no": bill_no }));
    for (product_id, new_stock) in stock_updates {
        publish(&state, "STOCK_UPDATED", serde_json::json!({ "product_id": product_id, "new_stock": new_stock }));
    }

    Ok(ApiResponse::ok(serde_json::json!({
        "sale_id": id,
        "items_restocked": lines.len(),
    })))
}
