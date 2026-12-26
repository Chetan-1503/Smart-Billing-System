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

use models::{Claims, LoginRequest, LogoutRequest, RefreshRequest, TokenResponse};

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

const REFRESH_DAYS: i64 = 30;

fn sign(state: &AppState, claims: &Claims) -> Result<String, AppError> {
    encode(&Header::default(), claims, &EncodingKey::from_secret(state.config.jwt_secret.as_bytes()))
        .map_err(|_| AppError::Internal("Failed to sign token".to_string()))
}

/// Issue an access token. `refresh_token` is passed through on renewal: the
/// desktop shell and its embedded dashboard share one session, so rotating it
/// on every use would sign one of them out.
fn token_response(
    state: &AppState,
    username: &str,
    user_id: &str,
    role: &str,
    refresh_token: String,
) -> Result<TokenResponse, AppError> {
    let expires = Utc::now() + Duration::hours(state.config.jwt_expiry_hours);
    let access_token = sign(state, &Claims {
        sub: user_id.to_string(),
        role: role.to_string(),
        exp: expires.timestamp() as usize,
        jti: Uuid::new_v4().to_string(),
        typ: "access".to_string(),
    })?;
    Ok(TokenResponse {
        access_token,
        refresh_token,
        token_type: "Bearer".to_string(),
        expires_at: expires.to_rfc3339(),
        role: role.to_string(),
        username: username.to_string(),
        user_id: user_id.to_string(),
    })
}

fn read_refresh_token(state: &AppState, token: &str) -> Result<(Claims, Uuid), AppError> {
    let invalid = || AppError::Unauthorized("Invalid refresh token".to_string());
    let claims = decode::<Claims>(
        token,
        &DecodingKey::from_secret(state.config.jwt_secret.as_bytes()),
        &Validation::default(),
    )
    .map_err(|_| invalid())?
    .claims;
    if claims.typ != "refresh" {
        return Err(invalid());
    }
    let session = Uuid::parse_str(&claims.jti).map_err(|_| invalid())?;
    Ok((claims, session))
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

    let session = Uuid::new_v4();
    let expires = Utc::now() + Duration::days(REFRESH_DAYS);
    sqlx::query("INSERT INTO refresh_sessions (id, user_id, expires_at) VALUES ($1, $2::uuid, $3)")
        .bind(session)
        .bind(&user_id)
        .bind(expires)
        .execute(pool)
        .await?;
    let refresh_token = sign(&state, &Claims {
        sub: user_id.clone(),
        role: role.clone(),
        exp: expires.timestamp() as usize,
        jti: session.to_string(),
        typ: "refresh".to_string(),
    })?;

    Ok(Json(token_response(&state, &username, &user_id, &role, refresh_token)?))
}

pub async fn refresh(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<RefreshRequest>,
) -> Result<Json<TokenResponse>, AppError> {
    let pool = require_pool(&state.pool)?;

    let (claims, session) = read_refresh_token(&state, &payload.refresh_token)?;

    // Disabling a user or logging out ends the session immediately.
    let (username, role, user_id): (String, String, String) = sqlx::query_as(
        r#"
        SELECT u.username, u.role, u.id::text
        FROM users u JOIN refresh_sessions s ON s.user_id = u.id
        WHERE u.id::text = $1 AND u.is_active = TRUE
          AND s.id = $2 AND s.revoked_at IS NULL AND s.expires_at > now()
        "#,
    )
    .bind(&claims.sub)
    .bind(session)
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| AppError::Unauthorized("Session has ended — sign in again".to_string()))?;

    Ok(Json(token_response(&state, &username, &user_id, &role, payload.refresh_token)?))
}

pub async fn logout(
    State(state): State<Arc<AppState>>,
    auth: AuthUser,
    body: Option<Json<LogoutRequest>>,
) -> Result<Json<serde_json::Value>, AppError> {
    let pool = require_pool(&state.pool)?;
    if let Some(token) = body.and_then(|Json(b)| b.refresh_token) {
        let (claims, session) = read_refresh_token(&state, &token)?;
        if claims.sub == auth.claims.sub {
            sqlx::query("UPDATE refresh_sessions SET revoked_at = now() WHERE id = $1 AND revoked_at IS NULL")
                .bind(session)
                .execute(pool)
                .await?;
        }
    }
    Ok(Json(json!({ "success": true, "message": "Signed out" })))
}

/// End every session a user has (password change, account disabled).
pub async fn revoke_sessions(pool: &sqlx::PgPool, user_id: Uuid) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE refresh_sessions SET revoked_at = now() WHERE user_id = $1 AND revoked_at IS NULL")
        .bind(user_id)
        .execute(pool)
        .await
        .map(|_| ())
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
