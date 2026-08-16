use axum::Json;
use serde::Serialize;
use serde_json::json;

/// Standard API response wrapper for consistent JSON shape.
///
/// Success responses:
/// ```json
/// { "success": true, "data": { ... } }
/// ```
///
/// List responses:
/// ```json
/// { "success": true, "data": [ ... ], "count": 42 }
/// ```
#[derive(Debug, Serialize)]
pub struct ApiResponse<T: Serialize> {
    pub success: bool,
    pub data: T,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub count: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
}

impl<T: Serialize> ApiResponse<T> {
    /// Wrap a single item in a success response.
    pub fn ok(data: T) -> Json<ApiResponse<T>> {
        Json(ApiResponse {
            success: true,
            data,
            count: None,
            message: None,
        })
    }

    /// Wrap a single item with a message.
    pub fn ok_with_message(data: T, message: impl Into<String>) -> Json<ApiResponse<T>> {
        Json(ApiResponse {
            success: true,
            data,
            count: None,
            message: Some(message.into()),
        })
    }
}

impl<T: Serialize> ApiResponse<Vec<T>> {
    /// Wrap a list of items, automatically setting the count.
    pub fn list(data: Vec<T>) -> Json<ApiResponse<Vec<T>>> {
        let count = data.len();
        Json(ApiResponse {
            success: true,
            data,
            count: Some(count),
            message: None,
        })
    }
}

/// Convenience for returning a simple status message.
pub fn ok_message(message: &str) -> Json<serde_json::Value> {
    Json(json!({
        "success": true,
        "message": message,
    }))
}
