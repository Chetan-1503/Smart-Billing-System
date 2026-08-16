use axum::extract::{FromRequestParts, State};
use axum::http::request::Parts;
use jsonwebtoken::{decode, DecodingKey, Validation};
use std::sync::Arc;

use crate::auth::models::Claims;
use crate::common::errors::AppError;
use crate::config::AppState;

/// Axum extractor that validates the JWT from the `Authorization: Bearer <token>` header.
///
/// Usage in a handler:
/// ```rust
/// async fn protected_route(auth: AuthUser) -> impl IntoResponse {
///     println!("Authenticated user: {}", auth.claims.sub);
/// }
/// ```
pub struct AuthUser {
    pub claims: Claims,
}

impl<S> FromRequestParts<S> for AuthUser
where
    Arc<AppState>: FromRequestParts<S, Rejection = std::convert::Infallible>,
    S: Send + Sync,
{
    type Rejection = AppError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        // Extract AppState
        let State(app_state) =
            State::<Arc<AppState>>::from_request_parts(parts, state)
                .await
                .map_err(|_| AppError::Internal("Failed to extract app state".to_string()))?;

        // Get Authorization header
        let auth_header = parts
            .headers
            .get("Authorization")
            .and_then(|v| v.to_str().ok())
            .ok_or_else(|| AppError::Unauthorized("Missing Authorization header".to_string()))?;

        // Extract Bearer token
        let token = auth_header
            .strip_prefix("Bearer ")
            .ok_or_else(|| AppError::Unauthorized("Invalid Authorization header format".to_string()))?;

        // Decode and validate JWT
        let token_data = decode::<Claims>(
            token,
            &DecodingKey::from_secret(app_state.config.jwt_secret.as_bytes()),
            &Validation::default(),
        )
        .map_err(|e| AppError::Unauthorized(format!("Invalid token: {}", e)))?;

        Ok(AuthUser {
            claims: token_data.claims,
        })
    }
}

/// Axum extractor that requires a specific role (or higher).
/// Use like: `RequireRole::<"MANAGER">` or build a custom extractor per role.
pub struct RequirePermission {
    pub claims: Claims,
}

impl RequirePermission {
    /// Check if the user's role has sufficient privilege.
    /// Role hierarchy: OWNER > ADMIN > MANAGER > CASHIER
    pub fn has_role_at_least(user_role: &str, required_role: &str) -> bool {
        let hierarchy = ["CASHIER", "ACCOUNTANT", "INVENTORY_MANAGER", "MANAGER", "ADMIN", "OWNER"];
        let user_level = hierarchy.iter().position(|&r| r == user_role).unwrap_or(0);
        let required_level = hierarchy.iter().position(|&r| r == required_role).unwrap_or(usize::MAX);
        user_level >= required_level
    }
}
