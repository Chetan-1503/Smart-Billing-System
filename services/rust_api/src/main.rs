use axum::{extract::State, http::StatusCode, routing::get, Json, Router};
use std::{net::SocketAddr, sync::Arc};
use tower_http::cors::{AllowOrigin, Any, CorsLayer};

use rust_api::config::{AppConfig, AppState};
use rust_api::database::{migrate, pool::create_pool};
use rust_api::*;

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()),
        )
        .init();

    let config = AppConfig::from_env();

    let server_port = config.server_port;
    let server_host = config.server_host.clone();
    let config_store_name = config.store_name.clone();
    let pool = create_pool(&config.database_url, &config.time_zone).await;
    if let Some(pool) = &pool {
        migrate::run(pool).await.expect("Database migration failed");
    }

    let (events, _) =
        tokio::sync::broadcast::channel::<String>(realtime::EVENT_CHANNEL_CAPACITY);

    let state = Arc::new(AppState { config: config.clone(), pool, events });

    let cors = if config.cors_origins.iter().any(|o| o == "*") {
        CorsLayer::new()
            .allow_origin(Any)
            .allow_methods(Any)
            .allow_headers(Any)
    } else {
        let origins: Vec<_> = config
            .cors_origins
            .iter()
            .filter_map(|o| o.parse().ok())
            .collect();
        CorsLayer::new()
            .allow_origin(AllowOrigin::list(origins))
            .allow_methods(Any)
            .allow_headers(Any)
    };

    let app = Router::new()
        .route("/health", get(health))
        .merge(auth::router())
        .merge(users::router())
        .merge(products::router())
        .merge(inventory::router())
        .merge(billing::router())
        .merge(payments::router())
        .merge(purchases::router())
        .merge(purchase_returns::router())
        .merge(suppliers::router())
        .merge(customers::router())
        .merge(returns::router())
        .merge(expenses::router())
        .merge(master_data::router())
        .merge(barcodes::router())
        .merge(reports::router())
        .merge(sync::router())
        .merge(registers::router())
        .merge(realtime::router())
        .merge(audit::router())
        .merge(analytics::router())
        .merge(admin::router())
        .merge(ai::router())
        .layer(axum::middleware::from_fn_with_state(
            state.clone(),
            middleware::rbac::rbac_guard,
        ))
        .layer(axum::middleware::from_fn(
            middleware::rate_limit::security_headers,
        ))
        .layer(cors)
        .with_state(state);

    let addr: SocketAddr = format!("{}:{}", server_host, server_port)
        .parse()
        .expect("Invalid SERVER_HOST/PORT configuration");
    tracing::info!(
        "Smart Billing Rust API Server ({}) listening on http://{}",
        config_store_name,
        addr
    );

    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .expect("Failed to bind TcpListener for Rust API");

    axum::serve(listener, app.into_make_service_with_connect_info::<SocketAddr>())
        .await
        .expect("Rust API Axum server failed to run");
}

async fn health(State(state): State<Arc<AppState>>) -> (StatusCode, Json<serde_json::Value>) {
    let database = match &state.pool {
        Some(pool) => sqlx::query("SELECT 1").execute(pool).await.is_ok(),
        None => false,
    };
    let (code, status) = if database { (StatusCode::OK, "ok") } else { (StatusCode::SERVICE_UNAVAILABLE, "degraded") };
    (code, Json(serde_json::json!({ "status": status, "service": "rust_api", "database": database })))
}
