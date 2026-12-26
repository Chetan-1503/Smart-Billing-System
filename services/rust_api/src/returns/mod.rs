use std::sync::Arc;

use axum::{
    extract::{Path, State},
    routing::get,
    Json, Router,
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;

use crate::common::errors::{require_pool, AppError};
use crate::common::response::ApiResponse;
use crate::billing::post_customer_entry;
use crate::common::money::{extract_gst, to_paise, to_rupees};
use crate::config::AppState;
use crate::middleware::auth_guard::AuthUser;
use crate::realtime::publish;

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/returns", get(list_returns).post(create_return))
        .route("/returns/{id}", get(get_return))
}

#[derive(Debug, Serialize, FromRow)]
pub struct ReturnRecord {
    pub id: Uuid,
    pub return_no: String,
    pub original_sale_id: Uuid,
    pub customer_id: Option<Uuid>,
    pub return_type: String,
    pub grand_total: f64,
    pub refund_method: Option<String>,
    pub reason: Option<String>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Serialize)]
pub struct ReturnResponse {
    pub return_record: ReturnRecord,
    pub items: Vec<ReturnItem>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct ReturnItem {
    pub id: Uuid,
    pub return_id: Uuid,
    pub product_id: Uuid,
    pub quantity: f64,
    pub unit_price: f64,
    pub line_total: f64,
    pub reason: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct CreateReturnRequest {
    pub original_sale_id: Uuid,
    pub return_type: Option<String>,
    pub refund_method: Option<String>,
    pub reason: Option<String>,
    pub items: Vec<CreateReturnItem>,
}

#[derive(Debug, Deserialize)]
pub struct CreateReturnItem {
    /// The bill line being returned. The refund is worked out from what was
    /// actually paid for it, never from a price sent by the client.
    pub sale_item_id: Uuid,
    pub quantity: f64,
    pub reason: Option<String>,
}

pub async fn list_returns(
    State(state): State<Arc<AppState>>,
) -> Result<Json<ApiResponse<Vec<ReturnRecord>>>, AppError> {
    let pool = require_pool(&state.pool)?;

    let returns = sqlx::query_as::<_, ReturnRecord>(
        "SELECT id, return_no, original_sale_id, customer_id, return_type, grand_total, refund_method, reason, created_at FROM returns ORDER BY created_at DESC",
    )
    .fetch_all(pool)
    .await?;

    Ok(ApiResponse::list(returns))
}

pub async fn get_return(
    State(state): State<Arc<AppState>>,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<ReturnResponse>>, AppError> {
    let pool = require_pool(&state.pool)?;

    let return_record = sqlx::query_as::<_, ReturnRecord>(
        "SELECT id, return_no, original_sale_id, customer_id, return_type, grand_total, refund_method, reason, created_at FROM returns WHERE id = $1",
    )
    .bind(id)
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| AppError::NotFound("Return not found".to_string()))?;

    let items = sqlx::query_as::<_, ReturnItem>(
        "SELECT id, return_id, product_id, quantity, unit_price, line_total, reason FROM return_items WHERE return_id = $1",
    )
    .bind(id)
    .fetch_all(pool)
    .await?;

    Ok(ApiResponse::ok(ReturnResponse { return_record, items }))
}

#[derive(FromRow)]
struct SoldLine {
    id: Uuid,
    product_id: Option<Uuid>,
    product_name: String,
    quantity: f64,
    line_total: f64,
    gst_rate: f64,
    returned_quantity: f64,
    refunded: f64,
}

pub async fn create_return(
    State(state): State<Arc<AppState>>,
    auth: AuthUser,
    Json(req): Json<CreateReturnRequest>,
) -> Result<Json<ApiResponse<ReturnResponse>>, AppError> {
    let pool = require_pool(&state.pool)?;
    let user = auth.user_id()?;
    if req.items.is_empty() {
        return Err(AppError::BadRequest("Select at least one item to return".into()));
    }

    let mut tx = pool.begin().await?;

    // Lock the bill so two people cannot return the same item at once.
    let (customer_id, status, split): (Option<Uuid>, String, Option<serde_json::Value>) =
        sqlx::query_as("SELECT customer_id, payment_status, payment_split FROM sales WHERE id = $1 FOR UPDATE")
            .bind(req.original_sale_id)
            .fetch_optional(&mut *tx)
            .await?
            .ok_or_else(|| AppError::NotFound("Original bill not found".to_string()))?;
    if status == "REFUNDED" {
        return Err(AppError::Conflict("This bill was cancelled — nothing left to return".into()));
    }

    let was_credit = split.as_ref().and_then(|s| s["credit"].as_f64()).unwrap_or(0.0) > 0.0;
    let refund_method = req
        .refund_method
        .as_deref()
        .map(str::to_uppercase)
        .unwrap_or_else(|| if was_credit { "CREDIT_NOTE" } else { "CASH" }.to_string());
    if !["CASH", "UPI", "CARD", "CREDIT_NOTE"].contains(&refund_method.as_str()) {
        return Err(AppError::BadRequest(format!("Unknown refund method: {refund_method}")));
    }
    if refund_method == "CREDIT_NOTE" && customer_id.is_none() {
        return Err(AppError::BadRequest("A credit note needs a bill with a saved customer".into()));
    }

    let mut lines: Vec<SoldLine> = sqlx::query_as(
        r#"
        SELECT si.id, p.id AS product_id, si.product_name, si.quantity, si.line_total, si.gst_rate,
               COALESCE((SELECT SUM(ri.quantity) FROM return_items ri WHERE ri.original_sale_item_id = si.id), 0) AS returned_quantity,
               COALESCE((SELECT SUM(ri.line_total) FROM return_items ri WHERE ri.original_sale_item_id = si.id), 0) AS refunded
        FROM sale_items si
        LEFT JOIN products p ON p.id = si.product_id OR (si.product_id IS NULL AND p.sku = si.sku)
        WHERE si.sale_id = $1
        "#,
    )
    .bind(req.original_sale_id)
    .fetch_all(&mut *tx)
    .await?;

    let return_id = Uuid::new_v4();
    let return_no = format!("RET-{}", &return_id.simple().to_string()[..10].to_uppercase());
    let return_type = req.return_type.unwrap_or_else(|| "REFUND".to_string());

    let mut total = 0;
    let mut total_tax = 0;
    let mut accepted: Vec<(ReturnItem, Uuid)> = Vec::with_capacity(req.items.len());

    for item in &req.items {
        let line = lines
            .iter_mut()
            .find(|l| l.id == item.sale_item_id)
            .ok_or_else(|| AppError::BadRequest("Item is not on this bill".into()))?;
        let product_id = line
            .product_id
            .ok_or_else(|| AppError::Conflict(format!("{} is no longer in the catalog", line.product_name)))?;
        let left = line.quantity - line.returned_quantity;
        if !item.quantity.is_finite() || item.quantity <= 0.0 {
            return Err(AppError::BadRequest("Return quantity must be positive".into()));
        }
        if item.quantity > left + 1e-9 {
            return Err(AppError::Conflict(format!(
                "Only {} of {} can still be returned",
                (left * 1000.0).round() / 1000.0,
                line.product_name
            )));
        }

        // The last units take whatever is left, so refunds never drift from
        // the amount paid by a rounding paisa.
        let refund = if (item.quantity - left).abs() < 1e-9 {
            to_paise(line.line_total) - to_paise(line.refunded)
        } else {
            to_paise(line.line_total * item.quantity / line.quantity)
        };
        let (_, cgst, sgst) = extract_gst(refund, line.gst_rate);
        total += refund;
        total_tax += cgst + sgst;
        line.returned_quantity += item.quantity;
        line.refunded += to_rupees(refund);

        accepted.push((
            ReturnItem {
                id: Uuid::new_v4(),
                return_id,
                product_id,
                quantity: item.quantity,
                unit_price: line.line_total / line.quantity,
                line_total: to_rupees(refund),
                reason: item.reason.clone(),
            },
            item.sale_item_id,
        ));
    }

    let grand_total = to_rupees(total);
    let created_at: DateTime<Utc> = sqlx::query_scalar(
        r#"
        INSERT INTO returns (id, return_no, original_sale_id, customer_id, return_type, subtotal, tax_refund,
                             grand_total, refund_method, reason, processed_by)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)
        RETURNING created_at
        "#,
    )
    .bind(return_id)
    .bind(&return_no)
    .bind(req.original_sale_id)
    .bind(customer_id)
    .bind(&return_type)
    .bind(to_rupees(total - total_tax))
    .bind(to_rupees(total_tax))
    .bind(grand_total)
    .bind(&refund_method)
    .bind(&req.reason)
    .bind(user)
    .fetch_one(&mut *tx)
    .await?;

    let mut stock_updates: Vec<(Uuid, Option<f64>)> = Vec::with_capacity(accepted.len());
    for (item, sale_item_id) in &accepted {
        sqlx::query(
            r#"
            INSERT INTO return_items (id, return_id, product_id, original_sale_item_id, quantity, unit_price, line_total, reason)
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
            "#,
        )
        .bind(item.id)
        .bind(return_id)
        .bind(item.product_id)
        .bind(sale_item_id)
        .bind(item.quantity)
        .bind(item.unit_price)
        .bind(item.line_total)
        .bind(&item.reason)
        .execute(&mut *tx)
        .await?;

        // Goods go back to the exact batches the sale took them from.
        let stock = crate::inventory::fefo::restock_from_reference(
            &mut tx, item.product_id, item.quantity, "SALE", req.original_sale_id, Some(user),
        )
        .await
        .map_err(AppError::Internal)?;
        stock_updates.push((item.product_id, stock));
    }

    let everything_back = lines.iter().all(|l| l.returned_quantity + 1e-9 >= l.quantity);
    sqlx::query("UPDATE sales SET return_status = $2, updated_at = now() WHERE id = $1")
        .bind(req.original_sale_id)
        .bind(if everything_back { "FULL" } else { "PARTIAL" })
        .execute(&mut *tx)
        .await?;

    // Only a credit note touches the customer's tab; a cash refund already
    // settled the matter at the counter. A negative balance is store credit.
    if let (Some(customer_id), "CREDIT_NOTE") = (customer_id, refund_method.as_str()) {
        let balance: f64 = sqlx::query_scalar(
            "UPDATE customers SET balance = balance - $1::float8::numeric, updated_at = now() WHERE id = $2 RETURNING balance::float8",
        )
        .bind(grand_total)
        .bind(customer_id)
        .fetch_one(&mut *tx)
        .await?;
        post_customer_entry(&mut tx, customer_id, "RETURN", -grand_total, balance, "RETURN", return_id, Some(user)).await?;
    }

    sqlx::query(
        "INSERT INTO audit_logs (user_id, username, action, entity_type, entity_id, new_value) \
         VALUES ($1, (SELECT username FROM users WHERE id = $1), 'RETURN_CREATED', 'return', $2, $3)",
    )
    .bind(user)
    .bind(return_id)
    .bind(serde_json::json!({ "return_no": return_no, "grand_total": grand_total, "refund_method": refund_method }))
    .execute(&mut *tx)
    .await?;

    tx.commit().await?;

    publish(&state, "RETURN_CREATED", serde_json::json!({
        "return_id": return_id,
        "return_no": return_no,
        "original_sale_id": req.original_sale_id,
        "grand_total": grand_total,
    }));
    for (product_id, new_stock) in stock_updates {
        publish(&state, "STOCK_UPDATED", serde_json::json!({ "product_id": product_id, "new_stock": new_stock }));
    }

    let return_record = ReturnRecord {
        id: return_id,
        return_no,
        original_sale_id: req.original_sale_id,
        customer_id,
        return_type,
        grand_total,
        refund_method: Some(refund_method),
        reason: req.reason,
        created_at,
    };
    let items = accepted.into_iter().map(|(item, _)| item).collect();

    Ok(ApiResponse::ok_with_message(ReturnResponse { return_record, items }, "Return processed"))
}
