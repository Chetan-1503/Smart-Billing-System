use std::sync::Arc;

use axum::{
    extract::{Path, State},
    routing::{delete, get, post},
    Json, Router,
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;

use crate::common::errors::{require_pool, AppError};
use crate::common::response::ApiResponse;
use crate::config::AppState;

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/products/{id}/barcodes", get(list_barcodes).post(add_barcode))
        .route("/products/{id}/barcodes/{barcode_id}", delete(remove_barcode))
        .route("/products/{id}/barcodes/{barcode_id}/primary", post(set_primary))
}

#[derive(Debug, Serialize, FromRow)]
pub struct ProductBarcode {
    pub id: Uuid,
    pub product_id: Uuid,
    pub barcode: String,
    pub barcode_type: String,
    pub is_primary: bool,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize)]
pub struct AddBarcodeRequest {
    pub barcode: String,
    pub barcode_type: Option<String>,
}

pub async fn list_barcodes(
    State(state): State<Arc<AppState>>,
    Path(product_id): Path<Uuid>,
) -> Result<Json<ApiResponse<Vec<ProductBarcode>>>, AppError> {
    let pool = require_pool(&state.pool)?;

    let rows = sqlx::query_as::<_, ProductBarcode>(
        "SELECT id, product_id, barcode, barcode_type, is_primary, created_at FROM product_barcodes WHERE product_id = $1 ORDER BY is_primary DESC, created_at ASC",
    )
    .bind(product_id)
    .fetch_all(pool)
    .await?;

    Ok(ApiResponse::list(rows))
}

pub async fn add_barcode(
    State(state): State<Arc<AppState>>,
    Path(product_id): Path<Uuid>,
    Json(req): Json<AddBarcodeRequest>,
) -> Result<Json<ApiResponse<ProductBarcode>>, AppError> {
    let pool = require_pool(&state.pool)?;

    let barcode = req.barcode.trim().to_string();
    if barcode.is_empty() {
        return Err(AppError::ValidationError("Barcode is required".into()));
    }

    // Check barcode uniqueness across all products
    let existing: Option<(Uuid,)> = sqlx::query_as(
        "SELECT product_id FROM product_barcodes WHERE barcode = $1",
    )
    .bind(&barcode)
    .fetch_optional(pool)
    .await?;

    if let Some((existing_product_id,)) = existing {
        if existing_product_id == product_id {
            return Err(AppError::Conflict("This barcode is already assigned to this product".to_string()));
        }
        return Err(AppError::Conflict(format!(
            "Barcode '{}' is already assigned to another product", barcode
        )));
    }

    // Also check the main products.barcode field
    let main: Option<(Uuid,)> = sqlx::query_as(
        "SELECT id FROM products WHERE barcode = $1 AND id != $2",
    )
    .bind(&barcode)
    .bind(product_id)
    .fetch_optional(pool)
    .await?;

    if main.is_some() {
        return Err(AppError::Conflict(format!(
            "Barcode '{}' is the main barcode of another product", barcode
        )));
    }

    let barcode_type = req.barcode_type.unwrap_or_else(|| "EAN13".to_string());

    let row = sqlx::query_as::<_, ProductBarcode>(
        r#"
        INSERT INTO product_barcodes (product_id, barcode, barcode_type, is_primary)
        VALUES ($1, $2, $3, FALSE)
        RETURNING id, product_id, barcode, barcode_type, is_primary, created_at
        "#,
    )
    .bind(product_id)
    .bind(&barcode)
    .bind(&barcode_type)
    .fetch_one(pool)
    .await
    .map_err(|e| {
        if let sqlx::Error::Database(ref db) = e {
            if db.constraint().unwrap_or("").contains("unique") {
                return AppError::Conflict(format!("Barcode '{}' already exists", barcode));
            }
        }
        AppError::Internal(format!("Failed to add barcode: {}", e))
    })?;

    Ok(ApiResponse::ok_with_message(row, "Barcode added"))
}

pub async fn remove_barcode(
    State(state): State<Arc<AppState>>,
    Path((product_id, barcode_id)): Path<(Uuid, Uuid)>,
) -> Result<Json<serde_json::Value>, AppError> {
    let pool = require_pool(&state.pool)?;

    let result = sqlx::query(
        "DELETE FROM product_barcodes WHERE id = $1 AND product_id = $2",
    )
    .bind(barcode_id)
    .bind(product_id)
    .execute(pool)
    .await?;

    if result.rows_affected() == 0 {
        return Err(AppError::NotFound("Barcode not found".to_string()));
    }

    Ok(crate::common::response::ok_message("Barcode removed"))
}

pub async fn set_primary(
    State(state): State<Arc<AppState>>,
    Path((product_id, barcode_id)): Path<(Uuid, Uuid)>,
) -> Result<Json<serde_json::Value>, AppError> {
    let pool = require_pool(&state.pool)?;

    let mut tx = pool.begin().await?;

    // Verify the barcode belongs to this product
    let exists: Option<(Uuid,)> = sqlx::query_as(
        "SELECT id FROM product_barcodes WHERE id = $1 AND product_id = $2",
    )
    .bind(barcode_id)
    .bind(product_id)
    .fetch_optional(&mut *tx)
    .await?;

    if exists.is_none() {
        return Err(AppError::NotFound("Barcode not found for this product".to_string()));
    }

    // Clear all primary flags for this product
    sqlx::query("UPDATE product_barcodes SET is_primary = FALSE WHERE product_id = $1")
        .bind(product_id)
        .execute(&mut *tx)
        .await?;

    // Set this one as primary
    sqlx::query("UPDATE product_barcodes SET is_primary = TRUE WHERE id = $1")
        .bind(barcode_id)
        .execute(&mut *tx)
        .await?;

    tx.commit().await?;

    Ok(crate::common::response::ok_message("Primary barcode set"))
}
