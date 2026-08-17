pub mod engine;

use std::sync::Arc;

use axum::{
    extract::{Query, State},
    routing::{get, post},
    Json, Router,
};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;

use crate::common::errors::{require_pool, AppError};
use crate::common::response::ApiResponse;
use crate::config::AppState;

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/sync/push", post(push_sync_events))
        .route("/sync/pull", get(pull_sync_events))
        .route("/sync/status", get(sync_status))
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct SyncEvent {
    pub event_id: String,
    pub device_id: String,
    pub event_type: String,
    pub payload: serde_json::Value,
    pub occurred_at: String,
}

#[derive(Debug, Deserialize)]
pub struct SyncEnvelope {
    pub events: Vec<SyncEvent>,
}

#[derive(Debug, Serialize)]
pub struct SyncIngestResult {
    pub accepted: usize,
    pub processed: usize,
    pub skipped_duplicates: usize,
    pub status: String,
}

#[derive(Debug, Deserialize)]
pub struct PullQuery {
    pub device_id: Option<String>,
    pub limit: Option<i64>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct SyncLogEntry {
    pub id: Uuid,
    pub event_type: String,
    pub device_id: String,
    pub aggregate_type: String,
    pub aggregate_id: String,
    pub occurred_at: chrono::DateTime<Utc>,
    pub status: String,
}

#[derive(Debug, Serialize)]
pub struct SyncStatus {
    pub pending: i64,
    pub processed: i64,
    pub failed: i64,
}

pub async fn push_sync_events(
    State(state): State<Arc<AppState>>,
    Json(envelope): Json<SyncEnvelope>,
) -> Result<Json<SyncIngestResult>, AppError> {
    if envelope.events.is_empty() {
        return Err(AppError::BadRequest("Envelope is empty".to_string()));
    }

    let pool = require_pool(&state.pool)?;

    let result = engine::process_sync_envelope(pool, envelope.events)
        .await
        .map_err(AppError::Internal)?;

    Ok(Json(result))
}

pub async fn pull_sync_events(
    State(state): State<Arc<AppState>>,
    Query(params): Query<PullQuery>,
) -> Result<Json<ApiResponse<Vec<SyncLogEntry>>>, AppError> {
    let pool = require_pool(&state.pool)?;

    let limit = params.limit.unwrap_or(100).min(1000);

    let events = sqlx::query_as::<_, SyncLogEntry>(
        r#"
        SELECT id, event_type, device_id, aggregate_type, aggregate_id, occurred_at, status
        FROM sync_events
        WHERE ($1::text IS NULL OR device_id = $1)
        ORDER BY occurred_at ASC
        LIMIT $2
        "#,
    )
    .bind(&params.device_id)
    .bind(limit)
    .fetch_all(pool)
    .await?;

    Ok(ApiResponse::list(events))
}

pub async fn sync_status(
    State(state): State<Arc<AppState>>,
) -> Result<Json<ApiResponse<SyncStatus>>, AppError> {
    let pool = require_pool(&state.pool)?;

    let pending: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM sync_events WHERE status = 'pending'",
    )
    .fetch_one(pool)
    .await?;

    let processed: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM sync_events WHERE status = 'processed'",
    )
    .fetch_one(pool)
    .await?;

    let failed: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM sync_events WHERE status = 'failed'",
    )
    .fetch_one(pool)
    .await?;

    Ok(ApiResponse::ok(SyncStatus {
        pending,
        processed,
        failed,
    }))
}
