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
use crate::config::AppState;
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
    pub product_id: Uuid,
    pub quantity: f64,
    pub unit_price: f64,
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

pub async fn create_return(
    State(state): State<Arc<AppState>>,
    Json(req): Json<CreateReturnRequest>,
) -> Result<Json<ApiResponse<ReturnResponse>>, AppError> {
    let pool = require_pool(&state.pool)?;

    let mut tx = pool.begin().await?;

    let return_id = Uuid::new_v4();
    let return_no = format!("RET-{}", Uuid::new_v4().simple().to_string().to_uppercase());
    let return_type = req.return_type.unwrap_or_else(|| "REFUND".to_string());

    // Resolve the customer from the original sale (when present)
    let customer_id: Option<Uuid> = sqlx::query_scalar("SELECT customer_id FROM sales WHERE id = $1")
        .bind(req.original_sale_id)
        .fetch_optional(&mut *tx)
        .await?;

    let mut grand_total: f64 = 0.0;
    let mut line_items: Vec<(Uuid, Uuid, f64, f64, f64, Option<String>)> =
        Vec::with_capacity(req.items.len());

    // First pass — compute totals so the parent row can be inserted before children
    for item in &req.items {
        let line_total = item.quantity * item.unit_price;
        grand_total += line_total;
        line_items.push((
            Uuid::new_v4(),
            item.product_id,
            item.quantity,
            item.unit_price,
            line_total,
            item.reason.clone(),
        ));
    }

    sqlx::query(
        r#"
        INSERT INTO returns (id, return_no, original_sale_id, customer_id, return_type, grand_total, refund_method, reason)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
        "#,
    )
    .bind(return_id)
    .bind(&return_no)
    .bind(req.original_sale_id)
    .bind(customer_id)
    .bind(&return_type)
    .bind(grand_total)
    .bind(&req.refund_method)
    .bind(&req.reason)
    .execute(&mut *tx)
    .await?;

    let mut items: Vec<ReturnItem> = Vec::with_capacity(req.items.len());
    let mut stock_updates: Vec<(Uuid, f64)> = Vec::with_capacity(req.items.len());

    for (item_id, product_id, quantity, unit_price, line_total, reason) in &line_items {
        sqlx::query(
            r#"
            INSERT INTO return_items (id, return_id, product_id, quantity, unit_price, line_total, reason)
            VALUES ($1, $2, $3, $4, $5, $6, $7)
            "#,
        )
        .bind(item_id)
        .bind(return_id)
        .bind(product_id)
        .bind(quantity)
        .bind(unit_price)
        .bind(line_total)
        .bind(reason)
        .execute(&mut *tx)
        .await?;

        // Restock the exact batch lanes the original sale consumed (FEFO).
        let new_stock = crate::inventory::fefo::restock_from_reference(
            &mut tx,
            *product_id,
            *quantity,
            "SALE",
            req.original_sale_id,
            None,
        )
        .await
        .map_err(AppError::Internal)?;

        if let Some(new_stock) = new_stock {
            stock_updates.push((*product_id, new_stock));
        }

        items.push(ReturnItem {
            id: *item_id,
            return_id,
            product_id: *product_id,
            quantity: *quantity,
            unit_price: *unit_price,
            line_total: *line_total,
            reason: reason.clone(),
        });
    }

    // Update original sale return status
    sqlx::query("UPDATE sales SET return_status = 'FULL', updated_at = now() WHERE id = $1")
        .bind(req.original_sale_id)
        .execute(&mut *tx)
        .await?;

    // Post the refund to the customer's ledger when the original sale had one,
// keeping the running balance and the cached balance in sync.
    if let Some(cid) = customer_id {
        let new_balance: Option<f64> = sqlx::query_scalar(
            "UPDATE customers SET balance = GREATEST(0, balance - $1), updated_at = now() WHERE id = $2 RETURNING balance::float8",
        )
        .bind(grand_total)
        .bind(cid)
        .fetch_optional(&mut *tx)
        .await?;

        if let Some(new_balance) = new_balance {
            sqlx::query(
                r#"
                INSERT INTO customer_transactions (customer_id, transaction_type, amount, balance_after, reference_type, reference_id, notes)
                VALUES ($1, 'RETURN', $2, $3, 'RETURN', $4, $5)
                "#,
            )
            .bind(cid)
            .bind(-grand_total)
            .bind(new_balance)
            .bind(return_id)
            .bind(&req.reason)
            .execute(&mut *tx)
            .await?;
        }
    }

    tx.commit().await?;

    publish(&state, "RETURN_CREATED", serde_json::json!({
        "return_id": return_id,
        "return_no": return_no,
        "original_sale_id": req.original_sale_id,
        "grand_total": grand_total,
    }));

    for (product_id, new_stock) in stock_updates {
        publish(&state, "STOCK_UPDATED", serde_json::json!({
            "product_id": product_id,
            "new_stock": new_stock,
        }));
    }

    let return_record = ReturnRecord {
        id: return_id,
        return_no,
        original_sale_id: req.original_sale_id,
        customer_id,
        return_type,
        grand_total,
        refund_method: req.refund_method,
        reason: req.reason,
        created_at: Utc::now(),
    };

    Ok(ApiResponse::ok_with_message(ReturnResponse { return_record, items }, "Return processed"))
}
