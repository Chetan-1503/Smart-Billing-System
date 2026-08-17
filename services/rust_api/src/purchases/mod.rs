use std::sync::Arc;

use axum::{
    extract::{Path, State},
    routing::{get, post},
    Json, Router,
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;

use crate::common::errors::{require_pool, AppError};
use crate::common::response::ApiResponse;
use crate::config::AppState;

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/purchases", get(list_purchases).post(create_purchase))
        .route("/purchases/{id}", get(get_purchase))
        .route("/purchases/{id}/receive", post(receive_purchase))
}

#[derive(Debug, Serialize, FromRow)]
pub struct Purchase {
    pub id: Uuid,
    pub purchase_no: String,
    pub supplier_id: Uuid,
    pub store_id: Uuid,
    pub status: String,
    pub subtotal: f64,
    pub tax_amount: f64,
    pub discount_amount: f64,
    pub grand_total: f64,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct PurchaseItem {
    pub id: Uuid,
    pub purchase_id: Uuid,
    pub product_id: Uuid,
    pub quantity_ordered: i32,
    pub quantity_received: i32,
    pub unit_cost: f64,
    pub line_total: f64,
}

#[derive(Debug, Serialize)]
pub struct PurchaseResponse {
    pub purchase: Purchase,
    pub items: Vec<PurchaseItem>,
}

#[derive(Debug, Deserialize)]
pub struct CreatePurchaseRequest {
    pub purchase_no: String,
    pub supplier_id: Uuid,
    pub store_id: Uuid,
    pub discount_amount: Option<f64>,
    pub items: Vec<CreatePurchaseItem>,
}

#[derive(Debug, Deserialize)]
pub struct CreatePurchaseItem {
    pub product_id: Uuid,
    pub quantity_ordered: i32,
    pub unit_cost: f64,
    pub gst_rate: Option<f64>,
}

pub async fn list_purchases(
    State(state): State<Arc<AppState>>,
) -> Result<Json<ApiResponse<Vec<Purchase>>>, AppError> {
    let pool = require_pool(&state.pool)?;

    let purchases = sqlx::query_as::<_, Purchase>(
        "SELECT id, purchase_no, supplier_id, store_id, status, subtotal, tax_amount, discount_amount, grand_total, created_at FROM purchases ORDER BY created_at DESC",
    )
    .fetch_all(pool)
    .await?;

    Ok(ApiResponse::list(purchases))
}

pub async fn get_purchase(
    State(state): State<Arc<AppState>>,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<PurchaseResponse>>, AppError> {
    let pool = require_pool(&state.pool)?;

    let purchase = sqlx::query_as::<_, Purchase>(
        "SELECT id, purchase_no, supplier_id, store_id, status, subtotal, tax_amount, discount_amount, grand_total, created_at FROM purchases WHERE id = $1",
    )
    .bind(id)
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| AppError::NotFound("Purchase not found".to_string()))?;

    let items = sqlx::query_as::<_, PurchaseItem>(
        "SELECT id, purchase_id, product_id, quantity_ordered, quantity_received, unit_cost, line_total FROM purchase_items WHERE purchase_id = $1",
    )
    .bind(id)
    .fetch_all(pool)
    .await?;

    Ok(ApiResponse::ok(PurchaseResponse { purchase, items }))
}

pub async fn create_purchase(
    State(state): State<Arc<AppState>>,
    Json(req): Json<CreatePurchaseRequest>,
) -> Result<Json<ApiResponse<PurchaseResponse>>, AppError> {
    let pool = require_pool(&state.pool)?;

    let mut tx = pool.begin().await?;

    let purchase_id = Uuid::new_v4();
    let mut subtotal: f64 = 0.0;
    let mut tax_total: f64 = 0.0;
    let mut items: Vec<PurchaseItem> = Vec::with_capacity(req.items.len());

    for item in &req.items {
        let gst_rate = item.gst_rate.unwrap_or(0.0);
        let line_total = item.quantity_ordered as f64 * item.unit_cost;
        let tax_amount = line_total * (gst_rate / 100.0);

        subtotal += line_total;
        tax_total += tax_amount;

        let item_id = Uuid::new_v4();

        sqlx::query(
            r#"
            INSERT INTO purchase_items (id, purchase_id, product_id, quantity_ordered, unit_cost, tax_amount, line_total)
            VALUES ($1, $2, $3, $4, $5, $6, $7)
            "#,
        )
        .bind(item_id)
        .bind(purchase_id)
        .bind(item.product_id)
        .bind(item.quantity_ordered)
        .bind(item.unit_cost)
        .bind(tax_amount)
        .bind(line_total)
        .execute(&mut *tx)
        .await?;

        items.push(PurchaseItem {
            id: item_id,
            purchase_id,
            product_id: item.product_id,
            quantity_ordered: item.quantity_ordered,
            quantity_received: 0,
            unit_cost: item.unit_cost,
            line_total,
        });
    }

    let discount = req.discount_amount.unwrap_or(0.0);
    let grand_total = subtotal + tax_total - discount;

    sqlx::query(
        r#"
        INSERT INTO purchases (id, purchase_no, supplier_id, store_id, status, subtotal, tax_amount, discount_amount, grand_total)
        VALUES ($1, $2, $3, $4, 'ORDERED', $5, $6, $7, $8)
        "#,
    )
    .bind(purchase_id)
    .bind(&req.purchase_no)
    .bind(req.supplier_id)
    .bind(req.store_id)
    .bind(subtotal)
    .bind(tax_total)
    .bind(discount)
    .bind(grand_total)
    .execute(&mut *tx)
    .await?;

    tx.commit().await?;

    let purchase = Purchase {
        id: purchase_id,
        purchase_no: req.purchase_no.clone(),
        supplier_id: req.supplier_id,
        store_id: req.store_id,
        status: "ORDERED".to_string(),
        subtotal,
        tax_amount: tax_total,
        discount_amount: discount,
        grand_total,
        created_at: Utc::now(),
    };

    Ok(ApiResponse::ok_with_message(PurchaseResponse { purchase, items }, "Purchase created"))
}

pub async fn receive_purchase(
    State(state): State<Arc<AppState>>,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<serde_json::Value>>, AppError> {
    let pool = require_pool(&state.pool)?;

    let mut tx = pool.begin().await?;

    let items = sqlx::query_as::<_, PurchaseItem>(
        "SELECT id, purchase_id, product_id, quantity_ordered, quantity_received, unit_cost, line_total FROM purchase_items WHERE purchase_id = $1",
    )
    .bind(id)
    .fetch_all(&mut *tx)
    .await?;

    for item in &items {
        if item.quantity_received >= item.quantity_ordered {
            continue;
        }

        let to_receive = item.quantity_ordered - item.quantity_received;

        // Add to inventory atomically
        sqlx::query("UPDATE products SET stock_quantity = stock_quantity + $1 WHERE id = $2")
            .bind(to_receive)
            .bind(item.product_id)
            .execute(&mut *tx)
            .await?;

        sqlx::query("UPDATE purchase_items SET quantity_received = quantity_ordered WHERE id = $1")
            .bind(item.id)
            .execute(&mut *tx)
            .await?;

        // Inventory ledger entry
        sqlx::query(
            r#"
            INSERT INTO inventory_transactions
                (product_id, transaction_type, reference_type, reference_id, quantity_change, quantity_before, quantity_after)
            SELECT id, 'PURCHASE', 'PURCHASE', $1, $2, stock_quantity - $2, stock_quantity
            FROM products WHERE id = $3
            "#,
        )
        .bind(id)
        .bind(to_receive)
        .bind(item.product_id)
        .execute(&mut *tx)
        .await?;
    }

    sqlx::query(
        "UPDATE purchases SET status = 'RECEIVED', received_date = now(), updated_at = now() WHERE id = $1",
    )
    .bind(id)
    .execute(&mut *tx)
    .await?;

    tx.commit().await?;

    Ok(ApiResponse::ok(serde_json::json!({
        "purchase_id": id,
        "status": "RECEIVED",
        "items_received": items.len(),
    })))
}
