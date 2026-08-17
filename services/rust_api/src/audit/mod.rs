use std::sync::Arc;

use axum::{
    extract::{Query, State},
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
        .route("/audit", get(list_audit_logs))
        .route("/audit/entity/{entity_type}", get(list_audit_by_entity))
}

#[derive(Debug, Serialize, FromRow)]
pub struct AuditLog {
    pub id: Uuid,
    pub user_id: Option<Uuid>,
    pub username: Option<String>,
    pub action: String,
    pub entity_type: String,
    pub entity_id: Option<Uuid>,
    pub old_value: Option<serde_json::Value>,
    pub new_value: Option<serde_json::Value>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize)]
pub struct AuditQuery {
    pub limit: Option<i64>,
    pub user_id: Option<Uuid>,
    pub action: Option<String>,
}

pub async fn list_audit_logs(
    State(state): State<Arc<AppState>>,
    Query(params): Query<AuditQuery>,
) -> Result<Json<ApiResponse<Vec<AuditLog>>>, AppError> {
    let pool = require_pool(&state.pool)?;

    let limit = params.limit.unwrap_or(100).min(1000);

    let logs = sqlx::query_as::<_, AuditLog>(
        r#"
        SELECT id, user_id, username, action, entity_type, entity_id, old_value, new_value, created_at
        FROM audit_logs
        WHERE ($1::uuid IS NULL OR user_id = $1)
          AND ($2::text IS NULL OR action = $2)
        ORDER BY created_at DESC
        LIMIT $3
        "#,
    )
    .bind(params.user_id)
    .bind(&params.action)
    .bind(limit)
    .fetch_all(pool)
    .await?;

    Ok(ApiResponse::list(logs))
}

pub async fn list_audit_by_entity(
    State(state): State<Arc<AppState>>,
    axum::extract::Path(entity_type): axum::extract::Path<String>,
) -> Result<Json<ApiResponse<Vec<AuditLog>>>, AppError> {
    let pool = require_pool(&state.pool)?;

    let logs = sqlx::query_as::<_, AuditLog>(
        r#"
        SELECT id, user_id, username, action, entity_type, entity_id, old_value, new_value, created_at
        FROM audit_logs
        WHERE entity_type = $1
        ORDER BY created_at DESC
        "#,
    )
    .bind(entity_type)
    .fetch_all(pool)
    .await?;

    Ok(ApiResponse::list(logs))
}
