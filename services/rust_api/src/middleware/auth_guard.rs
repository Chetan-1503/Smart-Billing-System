use axum::extract::{FromRef, FromRequestParts, State};
use axum::http::{header, request::Parts, HeaderMap};
use jsonwebtoken::{decode, DecodingKey, Validation};
use std::sync::Arc;

use crate::auth::models::Claims;
use crate::common::errors::AppError;
use crate::config::AppState;

/// Axum extractor that validates the JWT from the `Authorization: Bearer <token>` header.
///
/// Usage in a handler:
/// ```ignore
/// async fn protected_route(auth: AuthUser) -> impl IntoResponse {
///     println!("Authenticated user: {}", auth.claims.sub);
/// }
/// ```
#[derive(Clone)]
pub struct AuthUser {
    pub claims: Claims,
}

impl AuthUser {
    pub fn user_id(&self) -> Result<uuid::Uuid, AppError> {
        uuid::Uuid::parse_str(&self.claims.sub)
            .map_err(|_| AppError::Unauthorized("Invalid user identity in token".to_string()))
    }
}

impl<S> FromRequestParts<S> for AuthUser
where
    S: Send + Sync,
    Arc<AppState>: FromRef<S>,
{
    type Rejection = AppError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        // Extract AppState
        let State(app_state) =
            State::<Arc<AppState>>::from_request_parts(parts, state)
                .await
                .map_err(|_| AppError::Internal("Failed to extract app state".to_string()))?;

        let token = bearer_token(&parts.headers)
            .ok_or_else(|| AppError::Unauthorized("Missing bearer token".to_string()))?;

        Ok(AuthUser { claims: verify_access(&token, &app_state.config.jwt_secret)? })
    }
}

/// Browsers cannot set headers on a WebSocket, so `/ws` clients pass the token
/// as a second sub-protocol: `new WebSocket(url, ['bearer', token])`.
pub fn bearer_token(headers: &HeaderMap) -> Option<String> {
    let text = |name| headers.get(name).and_then(|v: &axum::http::HeaderValue| v.to_str().ok());
    if let Some(token) = text(header::AUTHORIZATION).and_then(|v| v.strip_prefix("Bearer ")) {
        return Some(token.to_string());
    }
    let (scheme, token) = text(header::SEC_WEBSOCKET_PROTOCOL)?.split_once(',')?;
    (scheme.trim() == "bearer").then(|| token.trim().to_string())
}

/// Decode a token and insist it is an *access* token: a stolen 30-day refresh
/// token must not work as a login.
pub fn verify_access(token: &str, secret: &str) -> Result<Claims, AppError> {
    let claims = decode::<Claims>(token, &DecodingKey::from_secret(secret.as_bytes()), &Validation::default())
        .map_err(|e| AppError::Unauthorized(format!("Invalid token: {e}")))?
        .claims;
    if claims.typ != "access" {
        return Err(AppError::Unauthorized("Not an access token".to_string()));
    }
    Ok(claims)
}
