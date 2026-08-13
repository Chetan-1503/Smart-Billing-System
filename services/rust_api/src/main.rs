mod handlers;
mod models;
mod sync_engine;

use axum::{
    routing::{get, post},
    Router,
};
use handlers::{
    adjust_inventory, create_product, get_inventory_stock, health, ingest_sync_events,
    list_products, login, AppState,
};
use sqlx::postgres::PgPoolOptions;
use std::{env, net::SocketAddr, sync::Arc, time::Duration};
use tower_http::cors::{Any, CorsLayer};

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .init();

    let db_url = env::var("DATABASE_URL").unwrap_or_else(|_| {
        "postgres://smart_billing:smart_billing@127.0.0.1:5432/smart_billing".to_string()
    });

    tracing::info!("Connecting to PostgreSQL pool at {}", db_url);

    let pool = match PgPoolOptions::new()
        .max_connections(10)
        .acquire_timeout(Duration::from_secs(3))
        .connect(&db_url)
        .await
    {
        Ok(p) => {
            tracing::info!("Successfully connected to PostgreSQL!");
            Some(p)
        }
        Err(err) => {
            tracing::warn!(
                "Failed to connect to PostgreSQL: {}. Running API server in offline stub mode.",
                err
            );
            None
        }
    };

    let state = Arc::new(AppState {
        jwt_secret: env::var("JWT_SECRET").unwrap_or_else(|_| "dev-secret-key".to_string()),
        pool,
    });

    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods(Any)
        .allow_headers(Any);

    let app = Router::new()
        .route("/health", get(health))
        .route("/auth/login", post(login))
        .route("/sync/events", post(ingest_sync_events))
        .route("/products", get(list_products).post(create_product))
        .route("/inventory/stock", get(get_inventory_stock))
        .route("/inventory/adjust", post(adjust_inventory))
        .layer(cors)
        .with_state(state);

    let port: u16 = env::var("PORT")
        .unwrap_or_else(|_| "8000".to_string())
        .parse()
        .unwrap_or(8000);

    let addr = SocketAddr::from(([0, 0, 0, 0], port));
    tracing::info!("Smart Billing Rust API Server listening on http://{}", addr);

    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .expect("Failed to bind TcpListener for Rust API");

    axum::serve(listener, app)
        .await
        .expect("Rust API Axum server failed to run");
}
