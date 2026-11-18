mod audit;
mod admin;
mod ai;
mod analytics;
mod auth;
mod barcodes;
mod billing;
mod common;
mod config;
mod customers;
mod database;
mod expenses;
mod inventory;
mod master_data;
mod middleware;
mod payments;
mod products;
mod purchase_returns;
mod purchases;
mod realtime;
mod registers;
mod reports;
mod returns;
mod suppliers;
mod sync;
mod users;

use axum::{routing::get, Json, Router};
use std::{net::SocketAddr, sync::Arc};
use tower_http::cors::{AllowOrigin, Any, CorsLayer};

use config::{AppConfig, AppState};
use database::pool::create_pool;

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .init();

    let config = AppConfig::from_env();

    if config.jwt_secret == "dev-secret-key-change-in-production" {
        tracing::warn!("JWT_SECRET is using the default development value — set a strong JWT_SECRET before deploying!");
    }

    let server_port = config.server_port;
    let server_host = config.server_host.clone();
    let config_store_name = config.store_name.clone();
    let config_redis_url = config.redis_url.clone();
    let pool = create_pool(&config.database_url).await;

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
            crate::middleware::rbac::rbac_guard,
        ))
        .layer(axum::middleware::from_fn(
            crate::middleware::rate_limit::security_headers,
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
    tracing::debug!("Redis configured at {} (realtime currently in-process)", config_redis_url);

    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .expect("Failed to bind TcpListener for Rust API");

    axum::serve(listener, app.into_make_service_with_connect_info::<SocketAddr>())
        .await
        .expect("Rust API Axum server failed to run");
}

async fn health() -> Json<serde_json::Value> {
    Json(serde_json::json!({"status": "ok", "service": "rust_api"}))
}
