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
use crate::config::AppState;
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
    pub created_at: DateTime<Utc>,
}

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
    pub cashier_id: Uuid,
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
    pub unit_price: f64,
    pub gst_rate: Option<f64>,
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
        "SELECT s.id, s.bill_no, s.counter_id, s.cashier_id, s.customer_name, s.customer_phone, s.customer_id, s.subtotal, s.tax_amount, s.discount_amount, s.grand_total, (SELECT p.payment_method FROM payments p WHERE p.sale_id = s.id LIMIT 1) AS payment_method, s.created_at FROM sales s WHERE 1 = 1"
    );

    if let Some(ref from) = params.from {
        qb.push(" AND s.created_at >= ").push_bind(from.as_str());
    }
    if let Some(ref to) = params.to {
        qb.push(" AND s.created_at <= ").push_bind(to.as_str());
    }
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
        "SELECT s.id, s.bill_no, s.counter_id, s.cashier_id, s.customer_name, s.customer_phone, s.customer_id, s.subtotal, s.tax_amount, s.discount_amount, s.grand_total, (SELECT p.payment_method FROM payments p WHERE p.sale_id = s.id LIMIT 1) AS payment_method, s.created_at FROM sales s WHERE id = $1",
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

/// Critical billing transaction — must be fully atomic.
/// BEGIN: create sale → create sale items → reduce inventory → create payment
/// → create inventory transaction → create audit record → COMMIT.
/// Any failure rolls the whole transaction back.
pub async fn create_sale(
    State(state): State<Arc<AppState>>,
    Json(req): Json<CreateSaleRequest>,
) -> Result<Json<ApiResponse<SaleResponse>>, AppError> {
    let pool = require_pool(&state.pool)?;

    if req.items.is_empty() {
        return Err(AppError::BadRequest("Sale must contain at least one item".to_string()));
    }

    let mut tx = pool.begin().await?;

    // Resolve terminal + validate the register session (sales may be attached to
    // an OPEN shift only, so closing a register is a stable money boundary).
    let terminal_id: Option<Uuid> = match req.terminal_code.as_deref() {
        Some(code) => sqlx::query_scalar("SELECT id FROM terminals WHERE code = $1 AND is_active = TRUE")
            .bind(code)
            .fetch_optional(&mut *tx)
            .await?,
        None => None,
    };

    if let Some(register_session_id) = req.register_session_id {
        let status: Option<String> = sqlx::query_scalar("SELECT status FROM register_sessions WHERE id = $1")
            .bind(register_session_id)
            .fetch_optional(&mut *tx)
            .await?;
        match status.as_deref() {
            Some("OPEN") => {}
            Some(_) => {
                return Err(AppError::Conflict(
                    "The selected register is not open — close it before opening a new one".into(),
                ))
            }
            None => return Err(AppError::NotFound("Register session not found".to_string())),
        }
    }

    let sale_id = Uuid::new_v4();
    let mut subtotal: f64 = 0.0;
    let mut item_discount_total: f64 = 0.0;
    let mut tax_total: f64 = 0.0;

    // First pass — compute totals so the parent row can be inserted before children
    let mut line_items: Vec<(Uuid, String, String, f64, f64, f64, f64, f64)> =
        Vec::with_capacity(req.items.len());

    for item in &req.items {
        let gst_rate = item.gst_rate.unwrap_or(0.0);
        let item_discount = item.discount_amount.unwrap_or(0.0);
        let line_total = item.quantity * item.unit_price - item_discount;
        let tax_amount = line_total * (gst_rate / 100.0);

        subtotal += item.quantity * item.unit_price;
        item_discount_total += item_discount;
        tax_total += tax_amount;

        line_items.push((
            Uuid::new_v4(),
            item.sku.clone(),
            item.product_name.clone(),
            item.quantity,
            item.unit_price,
            item_discount,
            gst_rate,
            line_total,
        ));
    }

    let discount = req.discount_amount.unwrap_or(0.0) + item_discount_total;
    let grand_total = subtotal - discount + tax_total;

    sqlx::query(
        r#"
        INSERT INTO sales (id, bill_no, counter_id, cashier_id, customer_name, customer_phone, customer_id, subtotal, tax_amount, discount_amount, grand_total, terminal_id, register_session_id, payment_split)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14)
        "#,
    )
    .bind(sale_id)
    .bind(&req.bill_no)
    .bind(&req.counter_id)
    .bind(req.cashier_id)
    .bind(&req.customer_name)
    .bind(&req.customer_phone)
    .bind(req.customer_id)
    .bind(subtotal)
    .bind(tax_total)
    .bind(discount)
    .bind(grand_total)
    .bind(terminal_id)
    .bind(req.register_session_id)
    .bind(&req.payment_split)
    .execute(&mut *tx)
    .await?;

    let mut items: Vec<SaleItem> = Vec::with_capacity(req.items.len());
    let mut stock_updates: Vec<(Uuid, String, f64)> = Vec::with_capacity(req.items.len());

    for (item_id, sku, product_name, quantity, unit_price, item_discount, gst_rate, line_total) in
        &line_items
    {
        // Resolve product_id from SKU for the sale_items row
        let product_id: Option<Uuid> = sqlx::query_scalar("SELECT id FROM products WHERE sku = $1")
            .bind(sku)
            .fetch_optional(&mut *tx)
            .await?;

        sqlx::query(
            r#"
            INSERT INTO sale_items (id, sale_id, product_id, sku, product_name, quantity, unit_price, discount_amount, gst_rate, line_total)
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)
            "#,
        )
        .bind(item_id)
        .bind(sale_id)
        .bind(product_id)
        .bind(sku)
        .bind(product_name)
        .bind(quantity)
        .bind(unit_price)
        .bind(item_discount)
        .bind(gst_rate)
        .bind(line_total)
        .execute(&mut *tx)
        .await?;

        items.push(SaleItem {
            id: *item_id,
            sale_id,
            product_id,
            sku: sku.clone(),
            product_name: product_name.clone(),
            quantity: *quantity,
            unit_price: *unit_price,
            discount_amount: *item_discount,
            gst_rate: *gst_rate,
            line_total: *line_total,
        });

        // Reduce inventory via FEFO batch lanes — never below available stock.
        let product_id = product_id.ok_or_else(|| {
            AppError::Conflict(format!("Insufficient stock for SKU {}", sku))
        })?;

        let (_, new_stock) = crate::inventory::fefo::deduct_fefo(
            &mut tx,
            product_id,
            *quantity,
            "SALE",
            "SALE",
            sale_id,
            Some(req.cashier_id),
        )
        .await
        .map_err(|e| {
            if e.contains("insufficient stock") {
                AppError::Conflict(format!("Insufficient stock for SKU {}", sku))
            } else {
                AppError::Internal(e)
            }
        })?;

        stock_updates.push((product_id, sku.clone(), new_stock));
    }

    // Payment record — always captured inside the same transaction
    let payment_no = format!("PAY-{}", Uuid::new_v4().simple().to_string().to_uppercase());
    let (payment_method, _) = crate::common::payment::derive_payment_method(
        req.payment_split.as_ref(),
        req.payment_method.as_deref(),
    );
    sqlx::query(
        r#"
        INSERT INTO payments (sale_id, payment_no, amount, payment_method, status, received_by)
        VALUES ($1, $2, $3, $4, 'PAID', $5)
        "#,
    )
    .bind(sale_id)
    .bind(&payment_no)
    .bind(grand_total)
    .bind(&payment_method)
    .bind(req.cashier_id)
    .execute(&mut *tx)
    .await?;

    // Credit sales are posted to the customer's ledger in the same transaction.
    if payment_method == "CREDIT" {
        if let Some(cid) = req.customer_id {
            let new_balance = sqlx::query_scalar::<_, f64>(
                "UPDATE customers SET balance = balance + $1, updated_at = now() WHERE id = $2 RETURNING balance::float8",
            )
            .bind(grand_total)
            .bind(cid)
            .fetch_optional(&mut *tx)
            .await?;

            if let Some(new_balance) = new_balance {
                sqlx::query(
                    r#"
                    INSERT INTO customer_transactions (customer_id, transaction_type, amount, balance_after, reference_type, reference_id)
                    VALUES ($1, 'SALE', $2, $3, 'SALE', $4)
                    "#,
                )
                .bind(cid)
                .bind(grand_total)
                .bind(new_balance)
                .bind(sale_id)
                .execute(&mut *tx)
                .await?;
            }
        }
    }

    // Audit record
    sqlx::query(
        r#"
        INSERT INTO audit_logs (user_id, action, entity_type, entity_id, new_value)
        VALUES ($1, 'SALE_CREATED', 'sale', $2, $3)
        "#,
    )
    .bind(req.cashier_id)
    .bind(sale_id)
    .bind(serde_json::json!({
        "bill_no": req.bill_no,
        "grand_total": grand_total,
    }))
    .execute(&mut *tx)
    .await?;

    tx.commit().await?;

    publish(&state, "SALE_CREATED", serde_json::json!({
        "sale_id": sale_id,
        "bill_no": req.bill_no,
        "grand_total": grand_total,
        "counter_id": req.counter_id,
    }));

    publish(&state, "PAYMENT_RECEIVED", serde_json::json!({
        "sale_id": sale_id,
        "amount": grand_total,
        "method": "CASH",
    }));

    for (product_id, sku, new_stock) in stock_updates {
        publish(&state, "STOCK_UPDATED", serde_json::json!({
            "product_id": product_id,
            "sku": sku,
            "new_stock": new_stock,
        }));
    }

    let sale = Sale {
        id: sale_id,
        bill_no: req.bill_no.clone(),
        counter_id: req.counter_id.clone(),
        cashier_id: req.cashier_id,
        customer_name: req.customer_name.clone(),
        customer_phone: req.customer_phone.clone(),
        customer_id: req.customer_id,
        subtotal,
        tax_amount: tax_total,
        discount_amount: discount,
        grand_total,
        payment_method: Some(payment_method),
        created_at: Utc::now(),
    };

    Ok(ApiResponse::ok_with_message(SaleResponse { sale, items }, "Sale completed"))
}

pub async fn cancel_sale(
    State(state): State<Arc<AppState>>,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<serde_json::Value>>, AppError> {
    let pool = require_pool(&state.pool)?;

    let mut tx = pool.begin().await?;

    let items = sqlx::query_as::<_, SaleItem>(
        "SELECT id, sale_id, product_id, sku, product_name, quantity, unit_price, discount_amount, gst_rate, line_total FROM sale_items WHERE sale_id = $1",
    )
    .bind(id)
    .fetch_all(&mut *tx)
    .await?;

    for item in &items {
        // Resolve product id (may be NULL on legacy/offline rows), then restore
        // the exact batch lanes this sale consumed (FEFO).
        let pid: Uuid = match item.product_id {
            Some(pid) => pid,
            None => match sqlx::query_scalar::<_, Uuid>(
                "SELECT id FROM products WHERE sku = $1",
            )
            .bind(&item.sku)
            .fetch_optional(&mut *tx)
            .await?
            {
                Some(pid) => pid,
                None => continue,
            },
        };

        let _ = crate::inventory::fefo::restock_from_reference(
            &mut tx, pid, item.quantity, "SALE", id, None,
        )
        .await
        .map_err(AppError::Internal)?;
    }

    // Mark sale as cancelled (payment_status -> REFUNDED, return_status -> FULL)
    sqlx::query(
        "UPDATE sales SET payment_status = 'REFUNDED', return_status = 'FULL', updated_at = now() WHERE id = $1",
    )
    .bind(id)
    .execute(&mut *tx)
    .await?;

    tx.commit().await?;

    Ok(ApiResponse::ok(serde_json::json!({
        "sale_id": id,
        "items_restocked": items.len(),
    })))
}
