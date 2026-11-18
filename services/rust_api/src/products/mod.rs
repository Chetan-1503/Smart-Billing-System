use std::sync::Arc;

use axum::{
    extract::{Path, State},
    routing::get,
    Json, Router,
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;

use crate::common::errors::{require_pool, AppError};
use crate::common::response::ApiResponse;
use crate::config::AppState;
use crate::realtime::publish;

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/products", get(list_products).post(create_product))
        .route("/products/{id}", get(get_product).put(update_product))
        .route("/products/{id}/history", get(product_history))
        .route("/products/barcode/{barcode}", get(get_product_by_barcode))
        .route("/products/barcodes", get(list_all_barcodes))
}

#[derive(Debug, Serialize, Deserialize, Clone, FromRow)]
pub struct Product {
    pub id: Uuid,
    pub sku: String,
    pub barcode: Option<String>,
    pub name: String,
    pub mrp: f64,
    pub cost_price: f64,
    pub selling_price: f64,
    pub gst_rate: f64,
    pub stock_quantity: f64,
    pub is_weighted: bool,
    pub quantity_precision: i32,
    pub is_active: bool,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize)]
pub struct CreateProductRequest {
    pub sku: String,
    pub name: String,
    pub mrp: f64,
    pub cost_price: f64,
    pub barcode: Option<String>,
    pub selling_price: Option<f64>,
    pub gst_rate: Option<f64>,
    pub stock_quantity: Option<f64>,
    pub is_weighted: Option<bool>,
    pub quantity_precision: Option<i32>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateProductRequest {
    pub name: Option<String>,
    pub mrp: Option<f64>,
    pub cost_price: Option<f64>,
    pub selling_price: Option<f64>,
    pub barcode: Option<String>,
    pub gst_rate: Option<f64>,
    pub is_active: Option<bool>,
    pub is_weighted: Option<bool>,
    pub quantity_precision: Option<i32>,
}

const PRODUCT_COLUMNS: &str =
    "id, sku, barcode, name, mrp, cost_price, selling_price, gst_rate, stock_quantity, is_weighted, quantity_precision, is_active, created_at";

pub async fn list_products(
    State(state): State<Arc<AppState>>,
) -> Result<Json<ApiResponse<Vec<Product>>>, AppError> {
    let pool = require_pool(&state.pool)?;

    let products = sqlx::query_as::<_, Product>(&format!(
        "SELECT {PRODUCT_COLUMNS} FROM products WHERE is_active = TRUE ORDER BY name ASC"
    ))
    .fetch_all(pool)
    .await?;

    Ok(ApiResponse::list(products))
}

pub async fn get_product(
    State(state): State<Arc<AppState>>,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<Product>>, AppError> {
    let pool = require_pool(&state.pool)?;

    let product = sqlx::query_as::<_, Product>(&format!(
        "SELECT {PRODUCT_COLUMNS} FROM products WHERE id = $1"
    ))
    .bind(id)
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| AppError::NotFound("Product not found".to_string()))?;

    Ok(ApiResponse::ok(product))
}

pub async fn get_product_by_barcode(
    State(state): State<Arc<AppState>>,
    Path(barcode): Path<String>,
) -> Result<Json<ApiResponse<Product>>, AppError> {
    let pool = require_pool(&state.pool)?;

    let product = sqlx::query_as::<_, Product>(&format!(
        r#"
        SELECT p.{PRODUCT_COLUMNS}
        FROM products p
        LEFT JOIN product_barcodes pb ON pb.product_id = p.id
        WHERE p.barcode = $1 OR pb.barcode = $1
        ORDER BY pb.is_primary DESC
        LIMIT 1
        "#
    ))
    .bind(&barcode)
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| AppError::NotFound("Product not found for barcode".to_string()))?;

    Ok(ApiResponse::ok(product))
}

pub async fn create_product(
    State(state): State<Arc<AppState>>,
    Json(req): Json<CreateProductRequest>,
) -> Result<Json<ApiResponse<Product>>, AppError> {
    let pool = require_pool(&state.pool)?;

    let gst_rate = req.gst_rate.unwrap_or(18.0);
    let stock_qty = req.stock_quantity.unwrap_or(0.0);
    let selling_price = req.selling_price.unwrap_or_else(|| req.mrp);
    let is_weighted = req.is_weighted.unwrap_or(false);
    let quantity_precision = req.quantity_precision.unwrap_or(2);

    let product = sqlx::query_as::<_, Product>(&format!(
        r#"
        INSERT INTO products (sku, barcode, name, mrp, cost_price, selling_price, gst_rate, stock_quantity, is_weighted, quantity_precision, is_active)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, TRUE)
        RETURNING {PRODUCT_COLUMNS}
        "#
    ))
    .bind(&req.sku)
    .bind(&req.barcode)
    .bind(&req.name)
    .bind(req.mrp)
    .bind(req.cost_price)
    .bind(selling_price)
    .bind(gst_rate)
    .bind(stock_qty)
    .bind(is_weighted)
    .bind(quantity_precision)
    .fetch_one(pool)
    .await?;

    publish(&state, "PRODUCT_UPDATED", serde_json::json!({
        "product_id": product.id,
        "sku": product.sku,
        "name": product.name,
        "selling_price": product.selling_price,
    }));

    Ok(ApiResponse::ok_with_message(product, "Product created"))
}

pub async fn update_product(
    State(state): State<Arc<AppState>>,
    Path(id): Path<Uuid>,
    Json(req): Json<UpdateProductRequest>,
) -> Result<Json<ApiResponse<Product>>, AppError> {
    let pool = require_pool(&state.pool)?;

    let product = sqlx::query_as::<_, Product>(&format!(
        r#"
        UPDATE products SET
            name = COALESCE($2, name),
            mrp = COALESCE($3, mrp),
            cost_price = COALESCE($4, cost_price),
            selling_price = COALESCE($5, selling_price),
            barcode = COALESCE($6, barcode),
            gst_rate = COALESCE($7, gst_rate),
            is_active = COALESCE($8, is_active),
            is_weighted = COALESCE($9, is_weighted),
            quantity_precision = COALESCE($10, quantity_precision)
        WHERE id = $1
        RETURNING {PRODUCT_COLUMNS}
        "#
    ))
    .bind(id)
    .bind(&req.name)
    .bind(req.mrp)
    .bind(req.cost_price)
    .bind(req.selling_price)
    .bind(&req.barcode)
    .bind(req.gst_rate)
    .bind(req.is_active)
    .bind(req.is_weighted)
    .bind(req.quantity_precision)
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| AppError::NotFound("Product not found".to_string()))?;

    publish(&state, "PRODUCT_UPDATED", serde_json::json!({
        "product_id": product.id,
        "sku": product.sku,
        "name": product.name,
        "selling_price": product.selling_price,
        "is_active": product.is_active,
    }));

    Ok(ApiResponse::ok_with_message(product, "Product updated"))
}

// ─── Product history: stock ledger + sales timeline ─────────────────────────

#[derive(Debug, Serialize, FromRow)]
pub struct HistoryLedgerRow {
    pub id: Uuid,
    pub transaction_type: String,
    pub reference_type: Option<String>,
    pub reference_id: Option<Uuid>,
    pub quantity_change: f64,
    pub quantity_before: f64,
    pub quantity_after: f64,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct HistorySaleRow {
    pub sale_id: Uuid,
    pub quantity: f64,
    pub unit_price: f64,
    pub line_total: f64,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Serialize)]
pub struct ProductHistory {
    pub ledger: Vec<HistoryLedgerRow>,
    pub sales: Vec<HistorySaleRow>,
}

/// GET /products/{id}/history — unified movement + sales timeline for one product.
pub async fn product_history(
    State(state): State<Arc<AppState>>,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<ProductHistory>>, AppError> {
    let pool = require_pool(&state.pool)?;

    let exists: Option<Uuid> = sqlx::query_scalar("SELECT id FROM products WHERE id = $1")
        .bind(id)
        .fetch_optional(pool)
        .await?;
    if exists.is_none() {
        return Err(AppError::NotFound("Product not found".to_string()));
    }

    // sale_items may carry product_id or only the SKU (legacy/offline rows).
    let ledger = sqlx::query_as::<_, HistoryLedgerRow>(
        r#"
        SELECT id, transaction_type, reference_type, reference_id,
               quantity_change, quantity_before, quantity_after, created_at
        FROM inventory_transactions
        WHERE product_id = $1
        ORDER BY created_at DESC
        LIMIT 200
        "#,
    )
    .bind(id)
    .fetch_all(pool)
    .await?;

    let sales = sqlx::query_as::<_, HistorySaleRow>(
        r#"
        SELECT s.id AS sale_id, si.quantity, si.unit_price, si.line_total, s.created_at
        FROM sale_items si
        JOIN sales s ON s.id = si.sale_id
        WHERE si.product_id = $1
           OR (si.product_id IS NULL AND si.sku = (SELECT sku FROM products WHERE id = $1))
        ORDER BY s.created_at DESC
        LIMIT 200
        "#,
    )
    .bind(id)
    .fetch_all(pool)
    .await?;

    Ok(ApiResponse::ok(ProductHistory { ledger, sales }))
}

#[derive(Debug, Serialize, FromRow)]
pub struct ProductBarcodeRow {
    pub id: Uuid,
    pub product_id: Uuid,
    pub barcode: String,
    pub barcode_type: String,
    pub is_primary: bool,
}

/// GET /products/barcodes — returns every extra barcode for catalog sync.
pub async fn list_all_barcodes(
    State(state): State<Arc<AppState>>,
) -> Result<Json<ApiResponse<Vec<ProductBarcodeRow>>>, AppError> {
    let pool = require_pool(&state.pool)?;

    let rows = sqlx::query_as::<_, ProductBarcodeRow>(
        "SELECT id, product_id, barcode, barcode_type, is_primary FROM product_barcodes ORDER BY product_id",
    )
    .fetch_all(pool)
    .await?;

    Ok(ApiResponse::list(rows))
}
