/// Central application configuration loaded from environment variables.
#[derive(Debug, Clone)]
pub struct AppConfig {
    pub database_url: String,
    pub jwt_secret: String,
    pub jwt_expiry_hours: i64,
    pub server_host: String,
    pub server_port: u16,
    pub store_name: String,
    /// IANA zone used for "today", daily totals and monthly reports.
    pub time_zone: String,
    /// Comma-separated allowed CORS origins. Use "*" to allow any origin (dev only).
    pub cors_origins: Vec<String>,
}

impl AppConfig {
    /// Load configuration from environment variables with sensible defaults.
    pub fn from_env() -> Self {
        Self {
            database_url: std::env::var("DATABASE_URL").unwrap_or_else(|_| {
                "postgres://smart_billing:smart_billing@127.0.0.1:5432/smart_billing".to_string()
            }),
            jwt_secret: load_jwt_secret(),
            jwt_expiry_hours: std::env::var("JWT_EXPIRY_HOURS")
                .unwrap_or_else(|_| "8".to_string())
                .parse()
                .unwrap_or(8),
            server_host: std::env::var("SERVER_HOST")
                .unwrap_or_else(|_| "0.0.0.0".to_string()),
            server_port: std::env::var("PORT")
                .unwrap_or_else(|_| "8000".to_string())
                .parse()
                .unwrap_or(8000),
            store_name: std::env::var("STORE_NAME")
                .unwrap_or_else(|_| "S-Mart".to_string()),
            time_zone: std::env::var("STORE_TIME_ZONE")
                .unwrap_or_else(|_| "Asia/Kolkata".to_string()),
            cors_origins: std::env::var("CORS_ORIGINS")
                .unwrap_or_else(|_| {
                    "http://localhost:4173,http://127.0.0.1:4173,http://localhost:5173,http://127.0.0.1:5173"
                        .to_string()
                })
                .split(',')
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect(),
        }
    }
}

/// `JWT_SECRET`, or a random secret created on first run and kept in
/// `.jwt_secret`. There is deliberately no built-in default: a secret printed
/// in a public repository would let anyone sign themselves in as the owner.
fn load_jwt_secret() -> String {
    if let Some(secret) = std::env::var("JWT_SECRET").ok().filter(|s| !s.trim().is_empty()) {
        return secret;
    }
    let path = std::path::Path::new(".jwt_secret");
    if let Some(secret) = std::fs::read_to_string(path).ok().filter(|s| s.trim().len() >= 32) {
        return secret.trim().to_string();
    }
    let secret = format!("{}{}", uuid::Uuid::new_v4().simple(), uuid::Uuid::new_v4().simple());
    if let Err(err) = std::fs::write(path, &secret) {
        tracing::warn!("Could not save .jwt_secret ({err}); sign-ins will reset on restart");
    }
    secret
}

/// Shared application state passed to all handlers via Axum's State extractor.
#[derive(Clone)]
pub struct AppState {
    pub config: AppConfig,
    pub pool: Option<sqlx::PgPool>,
    /// Broadcast channel used to push real-time events to WebSocket clients.
    pub events: tokio::sync::broadcast::Sender<String>,
}
