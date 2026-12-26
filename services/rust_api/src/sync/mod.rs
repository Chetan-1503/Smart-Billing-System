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
use crate::middleware::{auth_guard::AuthUser, rbac};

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
    pub failed: usize,
    /// `success`, or `partial` when any event failed.
    pub status: String,
    /// One entry per event, in the order received. Devices must keep every
    /// event whose status is `failed` and send it again.
    pub results: Vec<EventOutcome>,
}

#[derive(Debug, Serialize)]
pub struct EventOutcome {
    pub event_id: String,
    /// `processed`, `duplicate` or `failed`.
    pub status: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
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

async fn actor_for(state: &AppState, auth: &AuthUser) -> Result<engine::Actor, AppError> {
    Ok(engine::Actor {
        user_id: auth.user_id()?,
        can_adjust_stock: rbac::allows(state, &auth.claims.sub, "STOCK_ADJUST").await?,
    })
}

pub async fn push_sync_events(
    State(state): State<Arc<AppState>>,
    auth: AuthUser,
    Json(envelope): Json<SyncEnvelope>,
) -> Result<Json<SyncIngestResult>, AppError> {
    if envelope.events.is_empty() {
        return Err(AppError::BadRequest("Envelope is empty".to_string()));
    }

    let actor = actor_for(&state, &auth).await?;
    let result = engine::process_sync_envelope(&state, envelope.events, actor)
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
    auth: AuthUser,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<serde_json::Value>>, AppError> {
    let pool = require_pool(&state.pool)?;
    let exists: bool = sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM sync_events WHERE id = $1)")
        .bind(id)
        .fetch_one(pool)
        .await?;
    if !exists {
        return Err(AppError::NotFound("Sync event not found".to_string()));
    }

    let actor = actor_for(&state, &auth).await?;
    match engine::process_event(&state, id, actor).await {
        Ok(true) => Ok(ApiResponse::ok_with_message(
            serde_json::json!({ "event_id": id, "status": "processed" }),
            "Event processed successfully",
        )),
        Ok(false) => Ok(ApiResponse::ok_with_message(
            serde_json::json!({ "event_id": id, "already_processed": true }),
            "Event was already processed",
        )),
        Err(err) => Err(AppError::Conflict(format!("Retry failed: {err}"))),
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
