use std::sync::Arc;

use axum::{
    extract::{Path, State},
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

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/customers", get(list_customers).post(create_customer))
        .route("/customers/{id}", get(get_customer).put(update_customer).delete(delete_customer))
        .route("/customers/{id}/transactions", get(list_customer_transactions))
        .route("/customers/{id}/payments", post(record_customer_payment))
        .route("/customers/{id}/adjustments", post(record_customer_adjustment))
}

#[derive(Debug, Serialize, FromRow)]
pub struct Customer {
    pub id: Uuid,
    pub code: Option<String>,
    pub name: String,
    pub phone: Option<String>,
    pub email: Option<String>,
    pub address: Option<String>,
    pub gstin: Option<String>,
    pub loyalty_points: i32,
    pub total_purchases: f64,
    pub balance: f64,
    pub credit_limit: Option<f64>,
    pub is_active: bool,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize)]
pub struct CreateCustomerRequest {
    pub name: String,
    pub phone: Option<String>,
    pub email: Option<String>,
    pub address: Option<String>,
    pub gstin: Option<String>,
    pub credit_limit: Option<f64>,
}

const CUSTOMER_COLUMNS: &str =
    "id, code, name, phone, email, address, gstin, loyalty_points, total_purchases, balance::float8 AS balance, credit_limit::float8 AS credit_limit, is_active, created_at";

pub async fn list_customers(
    State(state): State<Arc<AppState>>,
) -> Result<Json<ApiResponse<Vec<Customer>>>, AppError> {
    let pool = require_pool(&state.pool)?;

    let customers = sqlx::query_as::<_, Customer>(&format!(
        "SELECT {CUSTOMER_COLUMNS} FROM customers WHERE is_active = TRUE ORDER BY name ASC"
    ))
    .fetch_all(pool)
    .await?;

    Ok(ApiResponse::list(customers))
}

pub async fn get_customer(
    State(state): State<Arc<AppState>>,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<Customer>>, AppError> {
    let pool = require_pool(&state.pool)?;

    let customer = sqlx::query_as::<_, Customer>(&format!(
        "SELECT {CUSTOMER_COLUMNS} FROM customers WHERE id = $1"
    ))
    .bind(id)
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| AppError::NotFound("Customer not found".to_string()))?;

    Ok(ApiResponse::ok(customer))
}

pub async fn create_customer(
    State(state): State<Arc<AppState>>,
    Json(req): Json<CreateCustomerRequest>,
) -> Result<Json<ApiResponse<Customer>>, AppError> {
    let pool = require_pool(&state.pool)?;

    let code = format!("CUS-{}", &Uuid::new_v4().simple().to_string()[..8].to_uppercase());

    let customer = sqlx::query_as::<_, Customer>(&format!(
        r#"
        INSERT INTO customers (code, name, phone, email, address, gstin, credit_limit, is_active)
        VALUES ($1, $2, $3, $4, $5, $6, $7::float8::numeric, TRUE)
        RETURNING {CUSTOMER_COLUMNS}
        "#
    ))
    .bind(code)
    .bind(&req.name)
    .bind(&req.phone)
    .bind(&req.email)
    .bind(&req.address)
    .bind(&req.gstin)
    .bind(req.credit_limit)
    .fetch_one(pool)
    .await?;

    Ok(ApiResponse::ok_with_message(customer, "Customer created"))
}

#[derive(Debug, Serialize, FromRow)]
pub struct CustomerTransaction {
    pub id: Uuid,
    pub customer_id: Uuid,
    pub transaction_type: String,
    pub amount: f64,
    pub balance_after: f64,
    pub reference_type: Option<String>,
    pub reference_id: Option<Uuid>,
    pub notes: Option<String>,
    pub created_at: DateTime<Utc>,
}

pub async fn list_customer_transactions(
    State(state): State<Arc<AppState>>,
    Path(customer_id): Path<Uuid>,
) -> Result<Json<ApiResponse<Vec<CustomerTransaction>>>, AppError> {
    let pool = require_pool(&state.pool)?;

    let rows = sqlx::query_as::<_, CustomerTransaction>(
        r#"
        SELECT id, customer_id, transaction_type, amount, balance_after, reference_type, reference_id, notes, created_at
        FROM customer_transactions
        WHERE customer_id = $1
        ORDER BY created_at DESC
        "#,
    )
    .bind(customer_id)
    .fetch_all(pool)
    .await?;

    Ok(ApiResponse::list(rows))
}

#[derive(Debug, Deserialize)]
pub struct RecordCustomerPaymentRequest {
    pub amount: f64,
    /// CASH (default), UPI or CARD. Cash is added to the open register shift.
    pub payment_method: Option<String>,
    pub notes: Option<String>,
}

pub async fn record_customer_payment(
    State(state): State<Arc<AppState>>,
    auth: crate::middleware::auth_guard::AuthUser,
    Path(customer_id): Path<Uuid>,
    Json(req): Json<RecordCustomerPaymentRequest>,
) -> Result<Json<ApiResponse<CustomerTransaction>>, AppError> {
    let pool = require_pool(&state.pool)?;
    let user = Uuid::parse_str(&auth.claims.sub).ok();

    if req.amount <= 0.0 {
        return Err(AppError::BadRequest("Payment amount must be positive".to_string()));
    }
    let method = req.payment_method.as_deref().unwrap_or("CASH").to_uppercase();
    if !["CASH", "UPI", "CARD"].contains(&method.as_str()) {
        return Err(AppError::BadRequest(format!("Unknown payment method: {method}")));
    }

    let mut tx = pool.begin().await?;

    let exists = sqlx::query_scalar::<_, Uuid>("SELECT id FROM customers WHERE id = $1 AND is_active = TRUE")
        .bind(customer_id)
        .fetch_optional(&mut *tx)
        .await?;
    if exists.is_none() {
        return Err(AppError::NotFound("Customer not found".to_string()));
    }

    // Reduce the customer's receivable and return the new balance.
    let new_balance: f64 =
        sqlx::query_scalar("UPDATE customers SET balance = balance - $1::float8::numeric, updated_at = now() WHERE id = $2 RETURNING balance::float8")
            .bind(req.amount)
            .bind(customer_id)
            .fetch_one(&mut *tx)
            .await?;

    let txn = sqlx::query_as::<_, CustomerTransaction>(
        r#"
        INSERT INTO customer_transactions (customer_id, transaction_type, amount, balance_after, reference_type, notes, created_by, payment_method)
        VALUES ($1, 'PAYMENT', -$2, $3, 'MANUAL', $4, $5, $6)
        RETURNING id, customer_id, transaction_type, amount, balance_after, reference_type, reference_id, notes, created_at
        "#,
    )
    .bind(customer_id)
    .bind(req.amount)
    .bind(new_balance)
    .bind(&req.notes)
    .bind(user)
    .bind(&method)
    .fetch_one(&mut *tx)
    .await?;

    tx.commit().await?;

    Ok(ApiResponse::ok_with_message(txn, "Customer payment recorded"))
}

#[derive(Debug, Deserialize)]
pub struct RecordCustomerAdjustmentRequest {
    pub amount: f64,
    pub notes: Option<String>,
}

pub async fn record_customer_adjustment(
    State(state): State<Arc<AppState>>,
    auth: crate::middleware::auth_guard::AuthUser,
    Path(customer_id): Path<Uuid>,
    Json(req): Json<RecordCustomerAdjustmentRequest>,
) -> Result<Json<ApiResponse<CustomerTransaction>>, AppError> {
    let pool = require_pool(&state.pool)?;
    let user = Uuid::parse_str(&auth.claims.sub).ok();

    if req.amount == 0.0 {
        return Err(AppError::BadRequest("Adjustment amount must be non-zero".to_string()));
    }

    let mut tx = pool.begin().await?;

    let exists = sqlx::query_scalar::<_, Uuid>("SELECT id FROM customers WHERE id = $1 AND is_active = TRUE")
        .bind(customer_id)
        .fetch_optional(&mut *tx)
        .await?;
    if exists.is_none() {
        return Err(AppError::NotFound("Customer not found".to_string()));
    }

    // Positive adjustment increases the receivable; negative reduces it.
    let new_balance: f64 = sqlx::query_scalar(
        "UPDATE customers SET balance = balance + $1::float8::numeric, updated_at = now() WHERE id = $2 RETURNING balance::float8",
    )
    .bind(req.amount)
    .bind(customer_id)
    .fetch_one(&mut *tx)
    .await?;

    let txn = sqlx::query_as::<_, CustomerTransaction>(
        r#"
        INSERT INTO customer_transactions (customer_id, transaction_type, amount, balance_after, reference_type, notes, created_by)
        VALUES ($1, 'CREDIT_NOTE', $2, $3, 'MANUAL', $4, $5)
        RETURNING id, customer_id, transaction_type, amount, balance_after, reference_type, reference_id, notes, created_at
        "#,
    )
    .bind(customer_id)
    .bind(req.amount)
    .bind(new_balance)
    .bind(&req.notes)
    .bind(user)
    .fetch_one(&mut *tx)
    .await?;

    tx.commit().await?;

    Ok(ApiResponse::ok_with_message(txn, "Customer adjustment recorded"))
}

#[derive(Debug, Deserialize)]
pub struct UpdateCustomerRequest {
    pub name: Option<String>,
    pub phone: Option<String>,
    pub email: Option<String>,
    pub address: Option<String>,
    pub gstin: Option<String>,
    pub credit_limit: Option<f64>,
}

pub async fn update_customer(
    State(state): State<Arc<AppState>>,
    Path(id): Path<Uuid>,
    Json(req): Json<UpdateCustomerRequest>,
) -> Result<Json<ApiResponse<Customer>>, AppError> {
    let pool = require_pool(&state.pool)?;
    let row = sqlx::query_as::<_, Customer>(&format!(
        r#"UPDATE customers SET name = COALESCE($2, name), phone = COALESCE($3, phone), email = COALESCE($4, email), address = COALESCE($5, address), gstin = COALESCE($6, gstin), credit_limit = COALESCE($7::float8::numeric, credit_limit), updated_at = now() WHERE id = $1 RETURNING {CUSTOMER_COLUMNS}"#
    ))
    .bind(id)
    .bind(&req.name)
    .bind(&req.phone)
    .bind(&req.email)
    .bind(&req.address)
    .bind(&req.gstin)
    .bind(req.credit_limit)
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| AppError::NotFound("Customer not found".to_string()))?;
    Ok(ApiResponse::ok_with_message(row, "Customer updated"))
}

pub async fn delete_customer(
    State(state): State<Arc<AppState>>,
    Path(id): Path<Uuid>,
) -> Result<Json<serde_json::Value>, AppError> {
    let pool = require_pool(&state.pool)?;
    let result = sqlx::query("UPDATE customers SET is_active = FALSE, updated_at = now() WHERE id = $1")
        .bind(id)
        .execute(pool)
        .await?;
    if result.rows_affected() == 0 {
        return Err(AppError::NotFound("Customer not found".to_string()));
    }
    Ok(crate::common::response::ok_message("Customer deactivated"))
}
