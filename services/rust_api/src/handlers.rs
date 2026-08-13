use axum::{extract::State, http::StatusCode, Json};
use chrono::{Duration, Utc};
use jsonwebtoken::{encode, EncodingKey, Header};
use serde_json::json;
use sqlx::PgPool;
use std::sync::Arc;
use uuid::Uuid;

use crate::models::{
    Claims, CreateProductRequest, InventoryAdjustRequest, Product, SyncEnvelope, SyncIngestResult,
};
use crate::sync_engine::process_sync_envelope;

#[derive(Clone)]
pub struct AppState {
    pub jwt_secret: String,
    pub pool: Option<PgPool>,
}

pub async fn health() -> Json<serde_json::Value> {
    Json(json!({"status": "ok", "service": "rust_api"}))
}

pub async fn login(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<serde_json::Value>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let username = payload["username"].as_str().unwrap_or("");
    let password = payload["password"].as_str().unwrap_or("");

    if username.trim().is_empty() || password.trim().is_empty() {
        return Err(StatusCode::UNAUTHORIZED);
    }

    let expiration = Utc::now() + Duration::hours(8);
    let claims = Claims {
        sub: username.to_string(),
        role: "cashier".to_string(),
        exp: expiration.timestamp() as usize,
        jti: Uuid::new_v4().to_string(),
    };

    let token = encode(
        &Header::default(),
        &claims,
        &EncodingKey::from_secret(state.jwt_secret.as_bytes()),
    )
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    Ok(Json(json!({
        "access_token": token,
        "token_type": "Bearer",
        "expires_at": expiration.to_rfc3339(),
    })))
}

pub async fn ingest_sync_events(
    State(state): State<Arc<AppState>>,
    Json(envelope): Json<SyncEnvelope>,
) -> Result<Json<SyncIngestResult>, StatusCode> {
    if envelope.events.is_empty() {
        return Err(StatusCode::BAD_REQUEST);
    }

    if let Some(pool) = &state.pool {
        let result = process_sync_envelope(pool, envelope.events)
            .await
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
        Ok(Json(result))
    } else {
        // Fallback for offline/no-db mode
        let count = envelope.events.len();
        Ok(Json(SyncIngestResult {
            accepted: count,
            processed: count,
            skipped_duplicates: 0,
            status: "queued_offline_stub".to_string(),
        }))
    }
}

pub async fn list_products(
    State(state): State<Arc<AppState>>,
) -> Result<Json<Vec<Product>>, StatusCode> {
    let pool = state.pool.as_ref().ok_or(StatusCode::SERVICE_UNAVAILABLE)?;

    let products = sqlx::query_as::<_, Product>(
        "SELECT id, sku, barcode, name, mrp, cost_price, gst_rate, stock_quantity, is_active, created_at FROM products ORDER BY name ASC",
    )
    .fetch_all(pool)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    Ok(Json(products))
}

pub async fn create_product(
    State(state): State<Arc<AppState>>,
    Json(req): Json<CreateProductRequest>,
) -> Result<Json<Product>, StatusCode> {
    let pool = state.pool.as_ref().ok_or(StatusCode::SERVICE_UNAVAILABLE)?;

    let id = Uuid::new_v4();
    let gst_rate = req.gst_rate.unwrap_or(18.0);
    let stock_qty = req.stock_quantity.unwrap_or(0);

    let product = sqlx::query_as::<_, Product>(
        r#"
        INSERT INTO products (id, sku, barcode, name, mrp, cost_price, gst_rate, stock_quantity, is_active)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, TRUE)
        RETURNING id, sku, barcode, name, mrp, cost_price, gst_rate, stock_quantity, is_active, created_at
        "#
    )
    .bind(id)
    .bind(&req.sku)
    .bind(&req.barcode)
    .bind(&req.name)
    .bind(req.mrp)
    .bind(req.cost_price)
    .bind(gst_rate)
    .bind(stock_qty)
    .fetch_one(pool)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    Ok(Json(product))
}

pub async fn get_inventory_stock(
    State(state): State<Arc<AppState>>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let pool = state.pool.as_ref().ok_or(StatusCode::SERVICE_UNAVAILABLE)?;

    let rows: Vec<(Uuid, String, String, i32)> = sqlx::query_as(
        "SELECT id, sku, name, stock_quantity FROM products WHERE is_active = TRUE ORDER BY name ASC"
    )
    .fetch_all(pool)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let items: Vec<serde_json::Value> = rows
        .into_iter()
        .map(|r| json!({"id": r.0, "sku": r.1, "name": r.2, "stock_quantity": r.3}))
        .collect();

    Ok(Json(json!({"items": items})))
}

pub async fn adjust_inventory(
    State(state): State<Arc<AppState>>,
    Json(req): Json<InventoryAdjustRequest>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let pool = state.pool.as_ref().ok_or(StatusCode::SERVICE_UNAVAILABLE)?;

    let mut tx = pool.begin().await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    sqlx::query("UPDATE products SET stock_quantity = stock_quantity + $1 WHERE id = $2")
        .bind(req.adjustment_qty)
        .bind(req.product_id)
        .execute(&mut *tx)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let adj_id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO inventory_adjustments (id, product_id, adjustment_qty, reason, adjusted_by) VALUES ($1, $2, $3, $4, $5)"
    )
    .bind(adj_id)
    .bind(req.product_id)
    .bind(req.adjustment_qty)
    .bind(&req.reason)
    .bind(&req.adjusted_by)
    .execute(&mut *tx)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    tx.commit().await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    Ok(Json(json!({
        "status": "success",
        "adjustment_id": adj_id,
        "product_id": req.product_id,
        "delta": req.adjustment_qty,
    })))
}
