pub mod engine;

use std::sync::Arc;

use axum::{
    extract::{Path, Query, State},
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
        .route("/sync/events", get(list_sync_events))
        .route("/sync/events/{id}/retry", post(retry_sync_event))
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
    pub error_detail: Option<String>,
    pub retry_count: i32,
    pub processed_at: Option<chrono::DateTime<Utc>>,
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

    let result = engine::process_sync_envelope(&state, envelope.events)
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
        SELECT id, event_type, device_id, aggregate_type, aggregate_id, occurred_at, status, error_detail, retry_count, processed_at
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

pub async fn list_sync_events(
    State(state): State<Arc<AppState>>,
    Query(params): Query<PullQuery>,
) -> Result<Json<ApiResponse<Vec<SyncLogEntry>>>, AppError> {
    let pool = require_pool(&state.pool)?;

    let limit = params.limit.unwrap_or(200).min(2000);

    let events = sqlx::query_as::<_, SyncLogEntry>(
        r#"
        SELECT id, event_type, device_id, aggregate_type, aggregate_id, occurred_at, status, error_detail, retry_count, processed_at
        FROM sync_events
        WHERE ($1::text IS NULL OR device_id = $1)
        ORDER BY occurred_at DESC
        LIMIT $2
        "#,
    )
    .bind(&params.device_id)
    .bind(limit)
    .fetch_all(pool)
    .await?;

    Ok(ApiResponse::list(events))
}

/// Manually re-run a previously failed sync event from its stored payload.
pub async fn retry_sync_event(
    State(state): State<Arc<AppState>>,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<serde_json::Value>>, AppError> {
    let pool = require_pool(&state.pool)?;

    let row: Option<(String, String, serde_json::Value)> = sqlx::query_as(
        "SELECT event_type, status, payload FROM sync_events WHERE id = $1",
    )
    .bind(id)
    .fetch_optional(pool)
    .await?;

    let Some((event_type, status, payload)) = row else {
        return Err(AppError::NotFound("Sync event not found".to_string()));
    };

    if status == "processed" {
        return Ok(ApiResponse::ok_with_message(
            serde_json::json!({ "event_id": id, "already_processed": true }),
            "Event was already processed",
        ));
    }

    let device_id = payload
        .get("device_id")
        .and_then(|v| v.as_str())
        .unwrap_or("ADMIN")
        .to_string();

    match engine::process_event(&state, id, &event_type, &device_id, &payload).await {
        Ok(()) => Ok(ApiResponse::ok_with_message(
            serde_json::json!({ "event_id": id, "status": "processed" }),
            "Event processed successfully",
        )),
        Err(err) => {
            sqlx::query(
                "UPDATE sync_events SET status = 'failed', error_detail = $2, retry_count = retry_count + 1 WHERE id = $1",
            )
            .bind(id)
            .bind(&err)
            .execute(pool)
            .await?;
            Err(AppError::Conflict(format!("Retry failed: {}", err)))
        }
    }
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
