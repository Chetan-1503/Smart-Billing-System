pub mod counts;
pub mod fefo;

use std::sync::Arc;

use axum::{
    extract::{Path, State},
    routing::{get, post},
    Json, Router,
};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;

use crate::common::errors::{require_pool, AppError};
use crate::common::response::ApiResponse;
use crate::config::AppState;
use crate::realtime::publish;

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/inventory", get(get_inventory_stock))
        .route("/inventory/{product_id}", get(get_inventory_by_product))
        .route("/inventory/adjust", post(adjust_inventory))
        .merge(counts::router())
}

#[derive(Debug, Serialize, FromRow)]
pub struct InventoryStock {
    pub product_id: Uuid,
    pub sku: String,
    pub name: String,
    pub stock_quantity: f64,
    pub min_stock_level: i32,
    pub stock_status: String,
}

#[derive(Debug, Deserialize)]
pub struct InventoryAdjustRequest {
    pub product_id: Uuid,
    pub adjustment_qty: f64,
    pub reason: String,
    pub adjusted_by: String,
}

pub async fn get_inventory_stock(
    State(state): State<Arc<AppState>>,
) -> Result<Json<ApiResponse<Vec<InventoryStock>>>, AppError> {
    let pool = require_pool(&state.pool)?;

    let rows = sqlx::query_as::<_, InventoryStock>(
        r#"
        SELECT
            id AS product_id,
            sku,
            name,
            stock_quantity,
            min_stock_level,
            CASE
                WHEN stock_quantity <= 0 THEN 'OUT_OF_STOCK'
                WHEN stock_quantity <= min_stock_level THEN 'LOW_STOCK'
                ELSE 'IN_STOCK'
            END AS stock_status
        FROM products
        WHERE is_active = TRUE
        ORDER BY name ASC
        "#,
    )
    .fetch_all(pool)
    .await?;

    Ok(ApiResponse::list(rows))
}

pub async fn get_inventory_by_product(
    State(state): State<Arc<AppState>>,
    Path(product_id): Path<Uuid>,
) -> Result<Json<ApiResponse<InventoryStock>>, AppError> {
    let pool = require_pool(&state.pool)?;

    let row = sqlx::query_as::<_, InventoryStock>(
        r#"
        SELECT
            id AS product_id,
            sku,
            name,
            stock_quantity,
            min_stock_level,
            CASE
                WHEN stock_quantity <= 0 THEN 'OUT_OF_STOCK'
                WHEN stock_quantity <= min_stock_level THEN 'LOW_STOCK'
                ELSE 'IN_STOCK'
            END AS stock_status
        FROM products
        WHERE id = $1
        "#,
    )
    .bind(product_id)
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| AppError::NotFound("Product not found".to_string()))?;

    Ok(ApiResponse::ok(row))
}

pub async fn adjust_inventory(
    State(state): State<Arc<AppState>>,
    Json(req): Json<InventoryAdjustRequest>,
) -> Result<Json<ApiResponse<serde_json::Value>>, AppError> {
    let pool = require_pool(&state.pool)?;

    let mut tx = pool.begin().await?;

    // Authoritative current stock, locked for the duration of the transaction
    let current: Option<f64> = sqlx::query_scalar(
        "SELECT stock_quantity FROM products WHERE id = $1 FOR UPDATE",
    )
    .bind(req.product_id)
    .fetch_optional(&mut *tx)
    .await?;

    let before = current.ok_or_else(|| AppError::NotFound("Product not found".to_string()))?;
    let after = before + req.adjustment_qty;

    if after < 0.0 {
        return Err(AppError::BadRequest("Adjustment would make stock negative".to_string()));
    }

    sqlx::query("UPDATE products SET stock_quantity = $1 WHERE id = $2")
        .bind(after)
        .bind(req.product_id)
        .execute(&mut *tx)
        .await?;

    // Stock adjustment record for auditability — its id is the ledger reference
    // (keeps reference_id non-null so /reports/ledger can always decode it).
    let adjustment_id: Uuid = sqlx::query_scalar(
        "INSERT INTO stock_adjustments (product_id, adjustment_qty, reason, adjusted_by) VALUES ($1, $2, $3, $4) RETURNING id",
    )
    .bind(req.product_id)
    .bind(req.adjustment_qty)
    .bind(&req.reason)
    .bind(&req.adjusted_by)
    .fetch_one(&mut *tx)
    .await?;

    // Inventory ledger entry — always recorded, never a blind overwrite
    sqlx::query(
        r#"
        INSERT INTO inventory_transactions
            (product_id, transaction_type, reference_type, reference_id, quantity_change, quantity_before, quantity_after, notes)
        VALUES ($1, 'ADJUSTMENT', 'MANUAL', $2, $3, $4, $5, $6)
        "#,
    )
    .bind(req.product_id)
    .bind(adjustment_id)
    .bind(req.adjustment_qty)
    .bind(before)
    .bind(after)
    .bind(&req.reason)
    .execute(&mut *tx)
    .await?;

    tx.commit().await?;

    publish(&state, "STOCK_UPDATED", serde_json::json!({
        "product_id": req.product_id,
        "adjustment_qty": req.adjustment_qty,
        "new_stock": after,
    }));

    Ok(ApiResponse::ok(serde_json::json!({
        "product_id": req.product_id,
        "adjustment_qty": req.adjustment_qty,
        "quantity_before": before,
        "quantity_after": after,
    })))
}
