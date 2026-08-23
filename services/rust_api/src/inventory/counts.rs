//! Stock-count sessions: snapshot expected stock, record physical counts,
//! then apply variances to product stock with full ledger + audit trail.

use std::sync::Arc;

use axum::{
    extract::{Path, Query, State},
    routing::{get, post},
    Json, Router,
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::FromRow;
use uuid::Uuid;

use crate::common::errors::{require_pool, AppError};
use crate::common::response::ApiResponse;
use crate::config::AppState;
use crate::middleware::auth_guard::AuthUser;
use crate::realtime::publish;

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route(
            "/inventory/counts",
            get(list_counts).post(create_count),
        )
        .route("/inventory/counts/{id}", get(get_count))
        .route("/inventory/counts/{id}/items/{item_id}", axum::routing::put(update_count_item))
        .route("/inventory/counts/{id}/complete", post(complete_count))
        .route("/inventory/counts/{id}/cancel", post(cancel_count))
}

#[derive(Debug, Serialize, FromRow)]
pub struct StockCountSession {
    pub id: Uuid,
    pub store_id: Option<Uuid>,
    pub status: String,
    pub category_filter: Option<String>,
    pub notes: Option<String>,
    pub started_by: Option<Uuid>,
    pub completed_by: Option<Uuid>,
    pub started_at: DateTime<Utc>,
    pub completed_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct CountSessionSummary {
    #[sqlx(flatten)]
    pub session: StockCountSession,
    pub items_total: i64,
    pub items_counted: i64,
    pub variance_units: i64,
    pub variance_value: f64,
}

#[derive(Debug, Serialize, FromRow)]
pub struct StockCountItem {
    pub id: Uuid,
    pub count_id: Uuid,
    pub product_id: Uuid,
    pub sku: String,
    pub name: String,
    pub category: Option<String>,
    pub expected_quantity: i32,
    pub counted_quantity: Option<i32>,
}

#[derive(Debug, Deserialize)]
pub struct CreateCountRequest {
    /// Restrict the count to one category (case-insensitive).
    pub category_filter: Option<String>,
    pub notes: Option<String>,
    pub store_id: Option<Uuid>,
}

#[derive(Debug, Deserialize)]
pub struct CountListFilter {
    pub status: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateCountItemRequest {
    pub counted_quantity: i32,
}

async fn write_count_audit(
    pool: &sqlx::PgPool,
    claims: &crate::auth::models::Claims,
    action: &str,
    entity_id: &Uuid,
    details: serde_json::Value,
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
        INSERT INTO audit_logs (user_id, username, action, entity_type, entity_id, new_value)
        VALUES ($1, $2, $3, 'stock_count', $4, $5)
        "#,
    )
    .bind(user_id)
    .bind(username)
    .bind(action)
    .bind(entity_id)
    .bind(details)
    .execute(pool)
    .await;
}

/// POST /inventory/counts — open a session and snapshot current stock.
pub async fn create_count(
    State(state): State<Arc<AppState>>,
    auth: AuthUser,
    Json(req): Json<CreateCountRequest>,
) -> Result<Json<ApiResponse<StockCountSession>>, AppError> {
    let pool = require_pool(&state.pool)?;

    let started_by = Uuid::parse_str(&auth.claims.sub)
        .map_err(|_| AppError::BadRequest("Invalid user identity in token".into()))?;
    let category_filter = req
        .category_filter
        .as_ref()
        .map(|c| c.trim().to_uppercase())
        .filter(|c| !c.is_empty());

    let mut tx = pool.begin().await?;

    let session: StockCountSession = sqlx::query_as::<_, StockCountSession>(
        r#"
        INSERT INTO stock_counts (store_id, status, category_filter, notes, started_by)
        VALUES ($1, 'OPEN', $2, $3, $4)
        RETURNING id, store_id, status, category_filter, notes, started_by, completed_by, started_at, completed_at
        "#,
    )
    .bind(req.store_id)
    .bind(&category_filter)
    .bind(req.notes.as_deref().map(str::trim).filter(|n| !n.is_empty()))
    .bind(started_by)
    .fetch_one(&mut *tx)
    .await?;

    // Snapshot every product (optionally scoped to a category) at this instant.
    sqlx::query(
        r#"
        INSERT INTO stock_count_items (count_id, product_id, expected_quantity)
        SELECT $1, p.id, p.stock_quantity
        FROM products p
        LEFT JOIN categories c ON c.id = p.category_id
        WHERE ($2::text IS NULL OR upper(c.name) = $2::text)
        ON CONFLICT (count_id, product_id) DO NOTHING
        "#,
    )
    .bind(session.id)
    .bind(&category_filter)
    .execute(&mut *tx)
    .await?;

    tx.commit().await?;

    Ok(ApiResponse::ok_with_message(session, "Stock count opened"))
}

/// GET /inventory/counts?status=OPEN — sessions with variance aggregates.
pub async fn list_counts(
    State(state): State<Arc<AppState>>,
    Query(filter): Query<CountListFilter>,
) -> Result<Json<ApiResponse<Vec<CountSessionSummary>>>, AppError> {
    let pool = require_pool(&state.pool)?;

    // Variance value uses cost price so shrinkage is expressed in money.
    let rows = sqlx::query_as::<_, CountSessionSummary>(
        r#"
        SELECT
            s.id, s.store_id, s.status, s.category_filter, s.notes,
            s.started_by, s.completed_by, s.started_at, s.completed_at,
            COUNT(i.id) AS items_total,
            COUNT(i.counted_quantity) AS items_counted,
            COALESCE(SUM(i.counted_quantity - i.expected_quantity), 0) AS variance_units,
            COALESCE(SUM((i.counted_quantity - i.expected_quantity) * p.cost_price), 0) AS variance_value
        FROM stock_counts s
        LEFT JOIN stock_count_items i ON i.count_id = s.id
        LEFT JOIN products p ON p.id = i.product_id
        WHERE ($1::text IS NULL OR s.status = $1::text)
        GROUP BY s.id
        ORDER BY s.started_at DESC
        LIMIT 100
        "#,
    )
    .bind(filter.status.as_deref())
    .fetch_all(pool)
    .await?;

    Ok(ApiResponse::list(rows))
}

/// GET /inventory/counts/{id} — session header + line items.
pub async fn get_count(
    State(state): State<Arc<AppState>>,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<CountDetail>>, AppError> {
    let pool = require_pool(&state.pool)?;

    let session = load_session(pool, id).await?;
    let items = sqlx::query_as::<_, StockCountItem>(
        r#"
        SELECT i.id, i.count_id, i.product_id, p.sku, p.name, c.name AS category,
               i.expected_quantity, i.counted_quantity
        FROM stock_count_items i
        JOIN products p ON p.id = i.product_id
        LEFT JOIN categories c ON c.id = p.category_id
        WHERE i.count_id = $1
        ORDER BY p.name
        "#,
    )
    .bind(id)
    .fetch_all(pool)
    .await?;

    Ok(ApiResponse::ok(CountDetail { session, items }))
}

#[derive(Debug, Serialize)]
pub struct CountDetail {
    #[serde(flatten)]
    pub session: StockCountSession,
    pub items: Vec<StockCountItem>,
}

/// PUT /inventory/counts/{id}/items/{item_id} — record a physical tally.
pub async fn update_count_item(
    State(state): State<Arc<AppState>>,
    Path((id, item_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<UpdateCountItemRequest>,
) -> Result<Json<ApiResponse<StockCountItem>>, AppError> {
    let pool = require_pool(&state.pool)?;

    ensure_open(pool, id).await?;

    if req.counted_quantity < 0 {
        return Err(AppError::BadRequest("Counted quantity cannot be negative".into()));
    }

    let updated: Option<StockCountItem> = sqlx::query_as::<_, StockCountItem>(
        r#"
        UPDATE stock_count_items i
        SET counted_quantity = $1
        FROM products p
        LEFT JOIN categories c ON c.id = p.category_id
        WHERE i.id = $2 AND i.count_id = $3 AND p.id = i.product_id
        RETURNING i.id, i.count_id, i.product_id, p.sku, p.name, c.name AS category,
                  i.expected_quantity, i.counted_quantity
        "#,
    )
    .bind(req.counted_quantity)
    .bind(item_id)
    .bind(id)
    .fetch_optional(pool)
    .await?;

    updated.map(ApiResponse::ok).ok_or_else(|| {
        AppError::NotFound("Count item not found in this session".to_string())
    })
}

/// POST /inventory/counts/{id}/complete — apply variances and close.
pub async fn complete_count(
    State(state): State<Arc<AppState>>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<serde_json::Value>>, AppError> {
    let pool = require_pool(&state.pool)?;

    ensure_open(pool, id).await?;
    let completed_by = Uuid::parse_str(&auth.claims.sub)
        .map_err(|_| AppError::BadRequest("Invalid user identity in token".into()))?;

    let mut tx = pool.begin().await?;

    // Items where a tally was entered and it differs from expectation.
    let variances: Vec<(Uuid, String, i32, i32)> = sqlx::query_as(
        r#"
        SELECT i.product_id, p.sku, i.expected_quantity, i.counted_quantity
        FROM stock_count_items i
        JOIN products p ON p.id = i.product_id
        WHERE i.count_id = $1
          AND i.counted_quantity IS NOT NULL
          AND i.counted_quantity <> i.expected_quantity
        FOR UPDATE OF i
        "#,
    )
    .bind(id)
    .fetch_all(&mut *tx)
    .await?;

    for (product_id, _sku, expected, counted) in &variances {
        let applied = sqlx::query_scalar::<_, i32>(
            "UPDATE products SET stock_quantity = $1, updated_at = now() WHERE id = $2 RETURNING stock_quantity",
        )
        .bind(counted)
        .bind(product_id)
        .fetch_optional(&mut *tx)
        .await?;

        if applied.is_none() {
            continue; // product vanished mid-count; skip
        }

        sqlx::query(
            r#"
            INSERT INTO inventory_transactions
                (product_id, transaction_type, reference_type, reference_id,
                 quantity_change, quantity_before, quantity_after)
            VALUES ($1, 'STOCK_COUNT', 'STOCK_COUNT', $2, $3, $4, $5)
            "#,
        )
        .bind(product_id)
        .bind(id)
        .bind(*counted - *expected)
        .bind(expected)
        .bind(counted)
        .execute(&mut *tx)
        .await?;

        publish(&state, "STOCK_UPDATED", json!({
            "product_id": product_id,
            "new_stock": counted,
        }));
    }

    sqlx::query(
        "UPDATE stock_counts SET status = 'COMPLETED', completed_by = $2, completed_at = now() WHERE id = $1",
    )
    .bind(id)
    .bind(completed_by)
    .execute(&mut *tx)
    .await?;

    tx.commit().await?;

    write_count_audit(
        pool,
        &auth.claims,
        "STOCK_COUNT_COMPLETED",
        &id,
        json!({
            "variances": variances.iter().map(|(pid, sku, exp, cnt)| json!({
                "product_id": pid,
                "sku": sku,
                "expected": exp,
                "counted": cnt,
                "change": cnt - exp,
            })).collect::<Vec<_>>(),
        }),
    )
    .await;

    Ok(ApiResponse::ok_with_message(
        json!({ "count_id": id, "adjusted_lines": variances.len() }),
        format!("Count completed — {} lines adjusted", variances.len()),
    ))
}

/// POST /inventory/counts/{id}/cancel — abandon without touching stock.
pub async fn cancel_count(
    State(state): State<Arc<AppState>>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
) -> Result<Json<serde_json::Value>, AppError> {
    let pool = require_pool(&state.pool)?;
    ensure_open(pool, id).await?;

    let result = sqlx::query(
        "UPDATE stock_counts SET status = 'CANCELLED', completed_at = now() WHERE id = $1",
    )
    .bind(id)
    .execute(pool)
    .await?;

    if result.rows_affected() == 0 {
        return Err(AppError::NotFound("Count not found".to_string()));
    }

    write_count_audit(pool, &auth.claims, "STOCK_COUNT_CANCELLED", &id, json!({})).await;

    Ok(crate::common::response::ok_message("Count cancelled"))
}

async fn load_session(pool: &sqlx::PgPool, id: Uuid) -> Result<StockCountSession, AppError> {
    sqlx::query_as::<_, StockCountSession>(
        "SELECT id, store_id, status, category_filter, notes, started_by, completed_by, started_at, completed_at \
         FROM stock_counts WHERE id = $1",
    )
    .bind(id)
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| AppError::NotFound("Stock count not found".to_string()))
}

async fn ensure_open(pool: &sqlx::PgPool, id: Uuid) -> Result<(), AppError> {
    let status: Option<String> = sqlx::query_scalar("SELECT status FROM stock_counts WHERE id = $1")
        .bind(id)
        .fetch_optional(pool)
        .await?;

    match status.as_deref() {
        None => Err(AppError::NotFound("Stock count not found".to_string())),
        Some("OPEN") => Ok(()),
        Some(other) => Err(AppError::BadRequest(format!(
            "Count is already {other}"
        ))),
    }
}
