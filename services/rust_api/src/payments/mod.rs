use std::sync::Arc;

use axum::{
    extract::{Path, State},
    routing::get,
    Json, Router,
};
use chrono::{DateTime, Utc};
use serde::Serialize;
use sqlx::FromRow;
use uuid::Uuid;

use crate::common::errors::{require_pool, AppError};
use crate::common::response::ApiResponse;
use crate::config::AppState;

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/payments", get(list_payments))
        .route("/payments/{id}", get(get_payment))
        .route("/payments/sale/{sale_id}", get(get_payments_by_sale))
}

#[derive(Debug, Serialize, FromRow)]
pub struct Payment {
    pub id: Uuid,
    pub sale_id: Uuid,
    pub amount: f64,
    pub payment_method: String,
    pub status: String,
    pub created_at: DateTime<Utc>,
}

pub async fn list_payments(
    State(state): State<Arc<AppState>>,
) -> Result<Json<ApiResponse<Vec<Payment>>>, AppError> {
    let pool = require_pool(&state.pool)?;

    let payments = sqlx::query_as::<_, Payment>(
        "SELECT id, sale_id, amount, payment_method, status, created_at FROM payments ORDER BY created_at DESC",
    )
    .fetch_all(pool)
    .await?;

    Ok(ApiResponse::list(payments))
}

pub async fn get_payment(
    State(state): State<Arc<AppState>>,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<Payment>>, AppError> {
    let pool = require_pool(&state.pool)?;

    let payment = sqlx::query_as::<_, Payment>(
        "SELECT id, sale_id, amount, payment_method, status, created_at FROM payments WHERE id = $1",
    )
    .bind(id)
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| AppError::NotFound("Payment not found".to_string()))?;

    Ok(ApiResponse::ok(payment))
}

pub async fn get_payments_by_sale(
    State(state): State<Arc<AppState>>,
    Path(sale_id): Path<Uuid>,
) -> Result<Json<ApiResponse<Vec<Payment>>>, AppError> {
    let pool = require_pool(&state.pool)?;

    let payments = sqlx::query_as::<_, Payment>(
        "SELECT id, sale_id, amount, payment_method, status, created_at FROM payments WHERE sale_id = $1 ORDER BY created_at ASC",
    )
    .bind(sale_id)
    .fetch_all(pool)
    .await?;

    Ok(ApiResponse::list(payments))
}
