pub mod models;

use argon2::{
    password_hash::{rand_core::OsRng, PasswordHash, PasswordHasher, PasswordVerifier, SaltString},
    Argon2,
};
use axum::{extract::State, routing::{get, post}, Json, Router};
use chrono::{Duration, Utc};
use jsonwebtoken::{decode, encode, DecodingKey, EncodingKey, Header, Validation};
use serde_json::json;
use std::sync::Arc;
use uuid::Uuid;

use crate::common::errors::{require_pool, AppError};
use crate::config::AppState;
use crate::middleware::auth_guard::AuthUser;

use models::{Claims, LoginRequest, RefreshRequest, TokenResponse};

pub fn router() -> Router<Arc<AppState>> {
    use axum::middleware;

    let sensitive = Router::new()
        .route("/auth/login", post(login))
        .route("/auth/refresh", post(refresh))
        .route_layer(middleware::from_fn(
            crate::middleware::rate_limit::rate_limit_auth,
        ));

    Router::new()
        .route("/auth/logout", post(logout))
        .route("/auth/me", get(me))
        .merge(sensitive)
}

pub fn hash_password(password: &str) -> Result<String, AppError> {
    let salt = SaltString::generate(&mut OsRng);
    Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map(|hash| hash.to_string())
        .map_err(|_| AppError::Internal("Failed to hash password".to_string()))
}

pub fn verify_password(password: &str, password_hash: &str) -> bool {
    PasswordHash::new(password_hash)
        .ok()
        .and_then(|parsed| {
            Argon2::default()
                .verify_password(password.as_bytes(), &parsed)
                .ok()
        })
        .is_some()
}

fn issue_tokens(
    state: &AppState,
    username: &str,
    user_id: &str,
    role: &str,
) -> Result<TokenResponse, AppError> {
    let now = Utc::now();
    let access_exp = now + Duration::hours(state.config.jwt_expiry_hours);
    let refresh_exp = now + Duration::days(30);

    let access_claims = Claims {
        sub: user_id.to_string(),
        role: role.to_string(),
        exp: access_exp.timestamp() as usize,
        jti: Uuid::new_v4().to_string(),
    };
    let refresh_claims = Claims {
        sub: user_id.to_string(),
        role: role.to_string(),
        exp: refresh_exp.timestamp() as usize,
        jti: Uuid::new_v4().to_string(),
    };

    let access_token = encode(
        &Header::default(),
        &access_claims,
        &EncodingKey::from_secret(state.config.jwt_secret.as_bytes()),
    )
    .map_err(|_| AppError::Internal("Failed to sign access token".to_string()))?;

    let refresh_token = encode(
        &Header::default(),
        &refresh_claims,
        &EncodingKey::from_secret(state.config.jwt_secret.as_bytes()),
    )
    .map_err(|_| AppError::Internal("Failed to sign refresh token".to_string()))?;

    Ok(TokenResponse {
        access_token,
        refresh_token,
        token_type: "Bearer".to_string(),
        expires_at: access_exp.to_rfc3339(),
        role: role.to_string(),
        username: username.to_string(),
    })
}

pub async fn login(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<LoginRequest>,
) -> Result<Json<TokenResponse>, AppError> {
    let pool = require_pool(&state.pool)?;

    let row: Option<(String, String, String, String)> = sqlx::query_as(
        "SELECT id::text, username, password_hash, role FROM users WHERE username = $1 AND is_active = TRUE",
    )
    .bind(&payload.username)
    .fetch_optional(pool)
    .await?;

    let (user_id, username, password_hash, role) = row
        .ok_or_else(|| AppError::Unauthorized("Invalid username or password".to_string()))?;

    if !verify_password(&payload.password, &password_hash) {
        return Err(AppError::Unauthorized("Invalid username or password".to_string()));
    }

    let tokens = issue_tokens(&state, &username, &user_id, &role)?;
    Ok(Json(tokens))
}

pub async fn refresh(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<RefreshRequest>,
) -> Result<Json<TokenResponse>, AppError> {
    let pool = require_pool(&state.pool)?;

    let data = decode::<Claims>(
        &payload.refresh_token,
        &DecodingKey::from_secret(state.config.jwt_secret.as_bytes()),
        &Validation::default(),
    )
    .map_err(|_| AppError::Unauthorized("Invalid refresh token".to_string()))?;

    let claims = data.claims;

    let row: Option<(String, String, String)> = sqlx::query_as(
        "SELECT username, role, id::text FROM users WHERE id::text = $1 AND is_active = TRUE",
    )
    .bind(&claims.sub)
    .fetch_optional(pool)
    .await?;

    let (username, role, user_id) = row
        .ok_or_else(|| AppError::Unauthorized("User no longer active".to_string()))?;

    let tokens = issue_tokens(&state, &username, &user_id, &role)?;
    Ok(Json(tokens))
}

pub async fn logout() -> Json<serde_json::Value> {
    Json(json!({ "success": true, "message": "Logged out. Client should discard tokens." }))
}

pub async fn me(
    State(state): State<Arc<AppState>>,
    auth: AuthUser,
) -> Result<Json<serde_json::Value>, AppError> {
    let pool = require_pool(&state.pool)?;
    let row: Option<(String,)> =
        sqlx::query_as("SELECT username FROM users WHERE id::text = $1")
            .bind(&auth.claims.sub)
            .fetch_optional(pool)
            .await?;
    let username = row.map(|r| r.0).unwrap_or_else(|| "user".to_string());
    Ok(Json(json!({
        "user_id": auth.claims.sub,
        "username": username,
        "role": auth.claims.role,
    })))
}
