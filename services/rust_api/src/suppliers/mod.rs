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

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/suppliers", get(list_suppliers).post(create_supplier))
        .route("/suppliers/{id}", get(get_supplier))
}

#[derive(Debug, Serialize, FromRow)]
pub struct Supplier {
    pub id: Uuid,
    pub code: String,
    pub name: String,
    pub contact_person: Option<String>,
    pub phone: Option<String>,
    pub email: Option<String>,
    pub address: Option<String>,
    pub gstin: Option<String>,
    pub outstanding_amount: f64,
    pub is_active: bool,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize)]
pub struct CreateSupplierRequest {
    pub name: String,
    pub contact_person: Option<String>,
    pub phone: Option<String>,
    pub email: Option<String>,
    pub address: Option<String>,
    pub gstin: Option<String>,
}

const SUPPLIER_COLUMNS: &str =
    "id, code, name, contact_person, phone, email, address, gstin, outstanding_amount, is_active, created_at";

pub async fn list_suppliers(
    State(state): State<Arc<AppState>>,
) -> Result<Json<ApiResponse<Vec<Supplier>>>, AppError> {
    let pool = require_pool(&state.pool)?;

    let suppliers = sqlx::query_as::<_, Supplier>(&format!(
        "SELECT {SUPPLIER_COLUMNS} FROM suppliers WHERE is_active = TRUE ORDER BY name ASC"
    ))
    .fetch_all(pool)
    .await?;

    Ok(ApiResponse::list(suppliers))
}

pub async fn get_supplier(
    State(state): State<Arc<AppState>>,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<Supplier>>, AppError> {
    let pool = require_pool(&state.pool)?;

    let supplier = sqlx::query_as::<_, Supplier>(&format!(
        "SELECT {SUPPLIER_COLUMNS} FROM suppliers WHERE id = $1"
    ))
    .bind(id)
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| AppError::NotFound("Supplier not found".to_string()))?;

    Ok(ApiResponse::ok(supplier))
}

pub async fn create_supplier(
    State(state): State<Arc<AppState>>,
    Json(req): Json<CreateSupplierRequest>,
) -> Result<Json<ApiResponse<Supplier>>, AppError> {
    let pool = require_pool(&state.pool)?;

    let code = format!("SUP-{}", Uuid::new_v4().simple().to_string().to_uppercase());

    let supplier = sqlx::query_as::<_, Supplier>(&format!(
        r#"
        INSERT INTO suppliers (code, name, contact_person, phone, email, address, gstin, is_active)
        VALUES ($1, $2, $3, $4, $5, $6, $7, TRUE)
        RETURNING {SUPPLIER_COLUMNS}
        "#
    ))
    .bind(code)
    .bind(&req.name)
    .bind(&req.contact_person)
    .bind(&req.phone)
    .bind(&req.email)
    .bind(&req.address)
    .bind(&req.gstin)
    .fetch_one(pool)
    .await?;

    Ok(ApiResponse::ok_with_message(supplier, "Supplier created"))
}
