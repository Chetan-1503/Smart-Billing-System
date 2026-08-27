use std::sync::Arc;

use axum::{
    extract::{Path, Query, State},
    routing::get,
    Json, Router,
};
use chrono::{DateTime, Datelike, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::FromRow;
use uuid::Uuid;

use crate::common::errors::{require_pool, AppError};
use crate::common::response::ApiResponse;
use crate::config::AppState;
use crate::middleware::auth_guard::AuthUser;

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/expenses", get(list_expenses).post(create_expense))
        .route("/expenses/summary", get(expense_summary))
        .route("/expenses/{id}", get(get_expense).put(update_expense).delete(delete_expense))
}

#[derive(Debug, Serialize, FromRow)]
pub struct Expense {
    pub id: Uuid,
    pub store_id: Option<Uuid>,
    pub category: String,
    pub description: String,
    pub amount: f64,
    pub expense_date: NaiveDate,
    pub payment_method: Option<String>,
    pub receipt_reference: Option<String>,
    pub recorded_by: Option<Uuid>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize)]
pub struct ExpenseFilter {
    pub from: Option<NaiveDate>,
    pub to: Option<NaiveDate>,
    pub category: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct CreateExpenseRequest {
    /// RENT, SALARY, UTILITIES, MAINTENANCE, TRANSPORT, MARKETING, OTHER…
    pub category: String,
    pub description: String,
    pub amount: f64,
    pub expense_date: Option<NaiveDate>,
    pub payment_method: Option<String>,
    pub receipt_reference: Option<String>,
    pub store_id: Option<Uuid>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct CategoryTotal {
    pub category: String,
    pub entry_count: i64,
    pub total: f64,
}

const EXPENSE_COLUMNS: &str = "id, store_id, category, description, amount, expense_date, \
     payment_method, receipt_reference, recorded_by, created_at";

pub async fn list_expenses(
    State(state): State<Arc<AppState>>,
    Query(filter): Query<ExpenseFilter>,
) -> Result<Json<ApiResponse<Vec<Expense>>>, AppError> {
    let pool = require_pool(&state.pool)?;

    let mut qb = sqlx::QueryBuilder::new(format!(
        "SELECT {EXPENSE_COLUMNS} FROM expenses WHERE 1 = 1"
    ));

    if let Some(from) = filter.from {
        qb.push(" AND expense_date >= ").push_bind(from);
    }
    if let Some(to) = filter.to {
        qb.push(" AND expense_date <= ").push_bind(to);
    }
    if let Some(category) = &filter.category {
        qb.push(" AND upper(category) = upper(")
            .push_bind(category)
            .push(")");
    }

    qb.push(" ORDER BY expense_date DESC, created_at DESC LIMIT 500");

    let rows = qb.build_query_as::<Expense>().fetch_all(pool).await?;
    Ok(ApiResponse::list(rows))
}

pub async fn create_expense(
    State(state): State<Arc<AppState>>,
    auth: AuthUser,
    Json(req): Json<CreateExpenseRequest>,
) -> Result<Json<ApiResponse<Expense>>, AppError> {
    let pool = require_pool(&state.pool)?;

    let category = req.category.trim().to_uppercase();
    if category.is_empty() {
        return Err(AppError::ValidationError("Category is required".into()));
    }
    if req.description.trim().is_empty() {
        return Err(AppError::BadRequest("Description is required".into()));
    }
    if !(req.amount.is_finite()) || req.amount <= 0.0 {
        return Err(AppError::ValidationError("Amount must be positive".into()));
    }

    let recorded_by = Uuid::parse_str(&auth.claims.sub)
        .map_err(|_| AppError::BadRequest("Invalid user identity in token".into()))?;
    let expense_date = req.expense_date.unwrap_or_else(|| Utc::now().date_naive());

    let expense = sqlx::query_as::<_, Expense>(
        &format!(
            r#"
            INSERT INTO expenses (store_id, category, description, amount, expense_date,
                                  payment_method, receipt_reference, recorded_by)
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
            RETURNING {EXPENSE_COLUMNS}
            "#
        ),
    )
    .bind(req.store_id)
    .bind(&category)
    .bind(req.description.trim())
    .bind(req.amount)
    .bind(expense_date)
    .bind(req.payment_method.as_deref().map(str::to_uppercase))
    .bind(req.receipt_reference)
    .bind(recorded_by)
    .fetch_one(pool)
    .await?;

    write_audit(
        pool,
        &auth.claims,
        "EXPENSE_CREATED",
        &expense.id,
        None,
        json!({
            "category": expense.category,
            "description": expense.description,
            "amount": expense.amount,
            "expense_date": expense.expense_date.to_string(),
        }),
    )
    .await;

    Ok(ApiResponse::ok_with_message(expense, "Expense recorded"))
}

pub async fn get_expense(
    State(state): State<Arc<AppState>>,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<Expense>>, AppError> {
    let pool = require_pool(&state.pool)?;
    let row = sqlx::query_as::<_, Expense>(&format!(
        "SELECT {EXPENSE_COLUMNS} FROM expenses WHERE id = $1"
    ))
    .bind(id)
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| AppError::NotFound("Expense not found".to_string()))?;
    Ok(ApiResponse::ok(row))
}

#[derive(Debug, Deserialize)]
pub struct UpdateExpenseRequest {
    pub category: Option<String>,
    pub description: Option<String>,
    pub amount: Option<f64>,
    pub expense_date: Option<NaiveDate>,
    pub payment_method: Option<String>,
    pub receipt_reference: Option<String>,
}

pub async fn update_expense(
    State(state): State<Arc<AppState>>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
    Json(req): Json<UpdateExpenseRequest>,
) -> Result<Json<ApiResponse<Expense>>, AppError> {
    let pool = require_pool(&state.pool)?;
    let row = sqlx::query_as::<_, Expense>(&format!(
        r#"UPDATE expenses SET category = COALESCE($2, category), description = COALESCE($3, description), amount = COALESCE($4, amount), expense_date = COALESCE($5, expense_date), payment_method = COALESCE($6, payment_method), receipt_reference = COALESCE($7, receipt_reference) WHERE id = $1 RETURNING {EXPENSE_COLUMNS}"#
    ))
    .bind(id)
    .bind(&req.category.map(|c| c.to_uppercase()))
    .bind(&req.description)
    .bind(req.amount)
    .bind(req.expense_date)
    .bind(&req.payment_method)
    .bind(&req.receipt_reference)
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| AppError::NotFound("Expense not found".to_string()))?;

    write_audit(pool, &auth.claims, "EXPENSE_UPDATED", &id, None, json!({"updated": true})).await;

    Ok(ApiResponse::ok_with_message(row, "Expense updated"))
}

pub async fn delete_expense(
    State(state): State<Arc<AppState>>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
) -> Result<Json<serde_json::Value>, AppError> {
    let pool = require_pool(&state.pool)?;

    let old: Option<Expense> = sqlx::query_as::<_, Expense>(
        &format!("SELECT {EXPENSE_COLUMNS} FROM expenses WHERE id = $1"),
    )
    .bind(id)
    .fetch_optional(pool)
    .await?;

    let old = old.ok_or_else(|| AppError::NotFound("Expense not found".to_string()))?;

    let result = sqlx::query("DELETE FROM expenses WHERE id = $1")
        .bind(id)
        .execute(pool)
        .await?;

    if result.rows_affected() == 0 {
        return Err(AppError::NotFound("Expense not found".to_string()));
    }

    write_audit(
        pool,
        &auth.claims,
        "EXPENSE_DELETED",
        &id,
        Some(json!({
            "category": old.category,
            "description": old.description,
            "amount": old.amount,
            "expense_date": old.expense_date.to_string(),
        })),
        json!(null),
    )
    .await;

    Ok(crate::common::response::ok_message("Expense deleted"))
}

/// Totals per category for a period (defaults to current month).
pub async fn expense_summary(
    State(state): State<Arc<AppState>>,
    Query(filter): Query<ExpenseFilter>,
) -> Result<Json<ApiResponse<Vec<CategoryTotal>>>, AppError> {
    let pool = require_pool(&state.pool)?;

    let today = Utc::now().date_naive();
    let from = filter
        .from
        .unwrap_or_else(|| today.with_day(1).unwrap_or(today));
    let to = filter.to.unwrap_or(today);

    let rows = sqlx::query_as::<_, CategoryTotal>(
        r#"
        SELECT category, COUNT(*) AS entry_count, SUM(amount) AS total
        FROM expenses
        WHERE expense_date BETWEEN $1 AND $2
        GROUP BY category
        ORDER BY total DESC
        "#,
    )
    .bind(from)
    .bind(to)
    .fetch_all(pool)
    .await?;

    Ok(ApiResponse::list(rows))
}

async fn write_audit(
    pool: &sqlx::PgPool,
    claims: &crate::auth::models::Claims,
    action: &str,
    entity_id: &Uuid,
    old_value: Option<serde_json::Value>,
    new_value: serde_json::Value,
) {
    let user_id = Uuid::parse_str(&claims.sub).ok();
    let username: Option<String> = match user_id {
        Some(uid) => sqlx::query_scalar("SELECT username FROM users WHERE id = $1")
            .bind(uid)
            .fetch_optional(pool)
            .await
            .ok()
            .flatten(),
        None => None,
    };

    let _ = sqlx::query(
        r#"
        INSERT INTO audit_logs (user_id, username, action, entity_type, entity_id, old_value, new_value)
        VALUES ($1, $2, $3, 'expense', $4, $5, $6)
        "#,
    )
    .bind(user_id)
    .bind(username)
    .bind(action)
    .bind(entity_id)
    .bind(old_value)
    .bind(new_value)
    .execute(pool)
    .await;
}
