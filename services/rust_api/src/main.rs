mod audit;
mod auth;
mod billing;
mod common;
mod config;
mod customers;
mod database;
mod inventory;
mod middleware;
mod payments;
mod products;
mod purchases;
mod realtime;
mod reports;
mod returns;
mod suppliers;
mod sync;
mod users;

use axum::{routing::get, Json, Router};
use std::{net::SocketAddr, sync::Arc};
use tower_http::cors::{Any, CorsLayer};

use config::{AppConfig, AppState};
use database::pool::create_pool;

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .init();

    let config = AppConfig::from_env();
    let server_port = config.server_port;
    let pool = create_pool(&config.database_url).await;

    let (events, _) =
        tokio::sync::broadcast::channel::<String>(realtime::EVENT_CHANNEL_CAPACITY);

    let state = Arc::new(AppState { config, pool, events });

    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods(Any)
        .allow_headers(Any);

    let app = Router::new()
        .route("/health", get(health))
        .merge(auth::router())
        .merge(users::router())
        .merge(products::router())
        .merge(inventory::router())
        .merge(billing::router())
        .merge(payments::router())
        .merge(purchases::router())
        .merge(suppliers::router())
        .merge(customers::router())
        .merge(returns::router())
        .merge(reports::router())
        .merge(sync::router())
        .merge(realtime::router())
        .merge(audit::router())
        .layer(cors)
        .with_state(state);

    let addr = SocketAddr::from(([0, 0, 0, 0], server_port));
    tracing::info!("Smart Billing Rust API Server listening on http://{}", addr);

    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .expect("Failed to bind TcpListener for Rust API");

    axum::serve(listener, app)
        .await
        .expect("Rust API Axum server failed to run");
}

async fn health() -> Json<serde_json::Value> {
    Json(serde_json::json!({"status": "ok", "service": "rust_api"}))
}
