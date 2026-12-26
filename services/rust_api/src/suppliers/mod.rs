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
        .route("/suppliers/{id}", get(get_supplier).put(update_supplier).delete(delete_supplier))
        .route("/suppliers/{id}/payments", get(list_supplier_payments).post(record_supplier_payment))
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

    let code = format!("SUP-{}", &Uuid::new_v4().simple().to_string()[..8].to_uppercase());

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

#[derive(Debug, Serialize, FromRow)]
pub struct SupplierPayment {
    pub id: Uuid,
    pub supplier_id: Uuid,
    pub purchase_id: Option<Uuid>,
    pub payment_no: String,
    pub amount: f64,
    pub payment_method: String,
    pub reference: Option<String>,
    pub paid_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize)]
pub struct RecordSupplierPaymentRequest {
    pub amount: f64,
    pub payment_method: Option<String>,
    pub purchase_id: Option<Uuid>,
    pub reference: Option<String>,
}

pub async fn record_supplier_payment(
    State(state): State<Arc<AppState>>,
    auth: crate::middleware::auth_guard::AuthUser,
    Path(supplier_id): Path<Uuid>,
    Json(req): Json<RecordSupplierPaymentRequest>,
) -> Result<Json<ApiResponse<SupplierPayment>>, AppError> {
    let pool = require_pool(&state.pool)?;
    let user = auth.user_id()?;

    if req.amount <= 0.0 {
        return Err(AppError::BadRequest("Payment amount must be positive".to_string()));
    }

    let mut tx = pool.begin().await?;

    let exists: Option<(Uuid,)> =
        sqlx::query_as("SELECT id FROM suppliers WHERE id = $1 AND is_active = TRUE")
            .bind(supplier_id)
            .fetch_optional(&mut *tx)
            .await?;
    if exists.is_none() {
        return Err(AppError::NotFound("Supplier not found".to_string()));
    }

    let payment_no = format!("SUPPAY-{}", Uuid::new_v4().simple().to_string().to_uppercase());

    let payment = sqlx::query_as::<_, SupplierPayment>(
        r#"
        INSERT INTO supplier_payments (supplier_id, purchase_id, payment_no, amount, payment_method, reference, recorded_by)
        VALUES ($1, $2, $3, $4, $5, $6, $7)
        RETURNING id, supplier_id, purchase_id, payment_no, amount, payment_method, reference, paid_at
        "#,
    )
    .bind(supplier_id)
    .bind(req.purchase_id)
    .bind(&payment_no)
    .bind(req.amount)
    .bind(req.payment_method.clone().unwrap_or_else(|| "CASH".to_string()))
    .bind(&req.reference)
    .bind(user)
    .fetch_one(&mut *tx)
    .await?;

    sqlx::query(
        "UPDATE suppliers SET outstanding_amount = GREATEST(0, outstanding_amount - $1), updated_at = now() WHERE id = $2",
    )
    .bind(req.amount)
    .bind(supplier_id)
    .execute(&mut *tx)
    .await?;

    // Post the payment to the supplier's running ledger.
    sqlx::query(
        r#"
        INSERT INTO supplier_transactions
            (supplier_id, transaction_type, amount, balance_after, reference_type, reference_id, created_by)
        VALUES ($1, 'PAYMENT', -$2, (SELECT outstanding_amount FROM suppliers WHERE id = $1), 'SUPPLIER_PAYMENT', $3, $4)
        "#,
    )
    .bind(supplier_id)
    .bind(req.amount)
    .bind(payment.id)
    .bind(user)
    .execute(&mut *tx)
    .await?;

    // Keep the purchase's payment_status in sync: PAID / PARTIAL / PENDING.
    if let Some(purchase_id) = req.purchase_id {
        let row: Option<(f64, f64)> = sqlx::query_as(
            r#"
            SELECT p.grand_total,
                   COALESCE((SELECT SUM(sp.amount)::float8 FROM supplier_payments sp WHERE sp.purchase_id = p.id), 0.0)::float8
            FROM purchases p WHERE p.id = $1
            "#,
        )
        .bind(purchase_id)
        .fetch_optional(&mut *tx)
        .await?;

        if let Some((grand_total, paid)) = row {
            let status = if paid + 1e-9 >= grand_total {
                "PAID"
            } else {
                "PARTIAL"
            };
            sqlx::query(
                "UPDATE purchases SET payment_status = $2, updated_at = now() WHERE id = $1",
            )
            .bind(purchase_id)
            .bind(status)
            .execute(&mut *tx)
            .await?;
        }
    }

    tx.commit().await?;

    Ok(ApiResponse::ok_with_message(payment, "Supplier payment recorded"))
}

pub async fn list_supplier_payments(
    State(state): State<Arc<AppState>>,
    Path(supplier_id): Path<Uuid>,
) -> Result<Json<ApiResponse<Vec<SupplierPayment>>>, AppError> {
    let pool = require_pool(&state.pool)?;

    let payments = sqlx::query_as::<_, SupplierPayment>(
        r#"
        SELECT id, supplier_id, purchase_id, payment_no, amount, payment_method, reference, paid_at
        FROM supplier_payments
        WHERE supplier_id = $1
        ORDER BY paid_at DESC
        "#,
    )
    .bind(supplier_id)
    .fetch_all(pool)
    .await?;

    Ok(ApiResponse::list(payments))
}

#[derive(Debug, Deserialize)]
pub struct UpdateSupplierRequest {
    pub name: Option<String>,
    pub contact_person: Option<String>,
    pub phone: Option<String>,
    pub email: Option<String>,
    pub address: Option<String>,
    pub gstin: Option<String>,
}

pub async fn update_supplier(
    State(state): State<Arc<AppState>>,
    Path(id): Path<Uuid>,
    Json(req): Json<UpdateSupplierRequest>,
) -> Result<Json<ApiResponse<Supplier>>, AppError> {
    let pool = require_pool(&state.pool)?;
    let row = sqlx::query_as::<_, Supplier>(&format!(
        r#"UPDATE suppliers SET name = COALESCE($2, name), contact_person = COALESCE($3, contact_person), phone = COALESCE($4, phone), email = COALESCE($5, email), address = COALESCE($6, address), gstin = COALESCE($7, gstin), updated_at = now() WHERE id = $1 RETURNING {SUPPLIER_COLUMNS}"#
    ))
    .bind(id)
    .bind(&req.name)
    .bind(&req.contact_person)
    .bind(&req.phone)
    .bind(&req.email)
    .bind(&req.address)
    .bind(&req.gstin)
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| AppError::NotFound("Supplier not found".to_string()))?;
    Ok(ApiResponse::ok_with_message(row, "Supplier updated"))
}

pub async fn delete_supplier(
    State(state): State<Arc<AppState>>,
    Path(id): Path<Uuid>,
) -> Result<Json<serde_json::Value>, AppError> {
    let pool = require_pool(&state.pool)?;
    let result = sqlx::query("UPDATE suppliers SET is_active = FALSE, updated_at = now() WHERE id = $1")
        .bind(id)
        .execute(pool)
        .await?;
    if result.rows_affected() == 0 {
        return Err(AppError::NotFound("Supplier not found".to_string()));
    }
    Ok(crate::common::response::ok_message("Supplier deactivated"))
}
