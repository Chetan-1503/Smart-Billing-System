use axum::{extract::State, http::StatusCode, routing::get, routing::post, Json, Router};
use chrono::{Duration, Utc};
use jsonwebtoken::{encode, EncodingKey, Header};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::{net::SocketAddr, sync::Arc};
use uuid::Uuid;

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .init();

    let state = Arc::new(AppState::new("dev-secret-key".to_owned()));

    let app = Router::new()
        .route("/health", get(health))
        .route("/auth/login", post(login))
        .route("/sync/events", post(ingest_sync_events))
        .with_state(state);
    let addr = SocketAddr::from(([127, 0, 0, 1], 8000));

    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .expect("failed to bind rust_api listener");

    axum::serve(listener, app)
        .await
        .expect("rust_api server failed");
}

async fn health() -> Json<serde_json::Value> {
    Json(json!({"status": "ok", "service": "rust_api"}))
}

#[derive(Clone)]
struct AppState {
    jwt_secret: String,
}

impl AppState {
    fn new(jwt_secret: String) -> Self {
        Self { jwt_secret }
    }
}

#[derive(Debug, Deserialize)]
struct LoginRequest {
    username: String,
    password: String,
}

#[derive(Debug, Serialize)]
struct LoginResponse {
    access_token: String,
    token_type: String,
    expires_at: String,
}

#[derive(Debug, Serialize)]
struct Claims {
    sub: String,
    role: String,
    exp: usize,
    jti: String,
}

async fn login(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<LoginRequest>,
) -> Result<Json<LoginResponse>, StatusCode> {
    if payload.username.trim().is_empty() || payload.password.trim().is_empty() {
        return Err(StatusCode::UNAUTHORIZED);
    }

    let expiration = Utc::now() + Duration::hours(8);
    let claims = Claims {
        sub: payload.username,
        role: "cashier".to_owned(),
        exp: expiration.timestamp() as usize,
        jti: Uuid::new_v4().to_string(),
    };

    let access_token = encode(
        &Header::default(),
        &claims,
        &EncodingKey::from_secret(state.jwt_secret.as_bytes()),
    )
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    Ok(Json(LoginResponse {
        access_token,
        token_type: "Bearer".to_owned(),
        expires_at: expiration.to_rfc3339(),
    }))
}

#[derive(Debug, Deserialize)]
struct SyncEvent {
    event_type: String,
    event_id: String,
    device_id: String,
    payload: serde_json::Value,
    occurred_at: String,
}

#[derive(Debug, Deserialize)]
struct SyncEnvelope {
    events: Vec<SyncEvent>,
}

async fn ingest_sync_events(
    Json(envelope): Json<SyncEnvelope>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    if envelope.events.is_empty() {
        return Err(StatusCode::BAD_REQUEST);
    }

    Ok(Json(json!({
        "accepted": envelope.events.len(),
        "status": "queued",
    })))
}
