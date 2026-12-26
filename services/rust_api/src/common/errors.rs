use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde_json::json;

/// Unified application error type. Implements `IntoResponse` so handlers
/// can return `Result<..., AppError>` and Axum will convert errors to
/// properly-structured JSON responses.
#[derive(Debug)]
pub enum AppError {
    /// 400 — malformed request data
    BadRequest(String),
    /// 401 — missing or invalid credentials
    Unauthorized(String),
    /// 403 — authenticated but insufficient permissions
    Forbidden(String),
    /// 404 — resource not found
    NotFound(String),
    /// 409 — conflict (e.g. duplicate entry)
    Conflict(String),
    /// 422 — validation failed
    ValidationError(String),
    /// 500 — unexpected server error
    Internal(String),
    /// 503 — database or service unavailable
    ServiceUnavailable(String),
}

impl std::fmt::Display for AppError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::BadRequest(msg) => write!(f, "Bad Request: {}", msg),
            Self::Unauthorized(msg) => write!(f, "Unauthorized: {}", msg),
            Self::Forbidden(msg) => write!(f, "Forbidden: {}", msg),
            Self::NotFound(msg) => write!(f, "Not Found: {}", msg),
            Self::Conflict(msg) => write!(f, "Conflict: {}", msg),
            Self::ValidationError(msg) => write!(f, "Validation Error: {}", msg),
            Self::Internal(msg) => write!(f, "Internal Server Error: {}", msg),
            Self::ServiceUnavailable(msg) => write!(f, "Service Unavailable: {}", msg),
        }
    }
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let (status, error_type, message) = match &self {
            Self::BadRequest(msg) => (StatusCode::BAD_REQUEST, "bad_request", msg.clone()),
            Self::Unauthorized(msg) => (StatusCode::UNAUTHORIZED, "unauthorized", msg.clone()),
            Self::Forbidden(msg) => (StatusCode::FORBIDDEN, "forbidden", msg.clone()),
            Self::NotFound(msg) => (StatusCode::NOT_FOUND, "not_found", msg.clone()),
            Self::Conflict(msg) => (StatusCode::CONFLICT, "conflict", msg.clone()),
            Self::ValidationError(msg) => {
                (StatusCode::UNPROCESSABLE_ENTITY, "validation_error", msg.clone())
            }
            Self::Internal(msg) => {
                tracing::error!("Internal server error: {}", msg);
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "internal_error",
                    "An internal error occurred".to_string(),
                )
            }
            Self::ServiceUnavailable(msg) => {
                (StatusCode::SERVICE_UNAVAILABLE, "service_unavailable", msg.clone())
            }
        };

        let body = json!({
            "error": {
                "type": error_type,
                "message": message,
            }
        });

        (status, Json(body)).into_response()
    }
}

impl From<sqlx::Error> for AppError {
    fn from(err: sqlx::Error) -> Self {
        // Mistakes in the request, not in the server.
        if let Some(db) = err.as_database_error() {
            if db.is_unique_violation() {
                return Self::Conflict("That number, code or name is already in use".to_string());
            }
            if db.is_foreign_key_violation() {
                return Self::BadRequest("The request refers to a record that does not exist".to_string());
            }
        }
        tracing::error!("Database error: {:?}", err);
        Self::Internal(format!("Database error: {}", err))
    }
}

/// Helper to require the PgPool from AppState, returning ServiceUnavailable if absent.
pub fn require_pool(pool: &Option<sqlx::PgPool>) -> Result<&sqlx::PgPool, AppError> {
    pool.as_ref().ok_or_else(|| {
        AppError::ServiceUnavailable("Database is not available".to_string())
    })
}
