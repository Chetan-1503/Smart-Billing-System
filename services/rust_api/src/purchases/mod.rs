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
use crate::realtime::publish;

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
    pub quantity_ordered: f64,
    pub quantity_received: f64,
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
    pub quantity_ordered: f64,
    pub unit_cost: f64,
    pub gst_rate: Option<f64>,
}

#[derive(Debug, Deserialize)]
pub struct ReceivePurchaseRequest {
    /// Optional per-item batch/lot metadata captured at the receiving counter.
    pub batch_assignments: Option<Vec<ReceiveBatchAssignment>>,
}

#[derive(Debug, Deserialize)]
pub struct ReceiveBatchAssignment {
    pub purchase_item_id: Uuid,
    pub batch_no: Option<String>,
    pub expiry_date: Option<chrono::NaiveDate>,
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
    let mut line_items: Vec<(Uuid, Uuid, f64, f64, f64, f64)> = Vec::with_capacity(req.items.len());

    // First pass — compute totals so the parent row can be inserted before children
    for item in &req.items {
        let gst_rate = item.gst_rate.unwrap_or(0.0);
        let line_total = item.quantity_ordered * item.unit_cost;
        let tax_amount = line_total * (gst_rate / 100.0);

        subtotal += line_total;
        tax_total += tax_amount;

        line_items.push((
            Uuid::new_v4(),
            item.product_id,
            item.quantity_ordered,
            item.unit_cost,
            tax_amount,
            line_total,
        ));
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

    let mut items: Vec<PurchaseItem> = Vec::with_capacity(req.items.len());

    for (item_id, product_id, quantity_ordered, unit_cost, tax_amount, line_total) in &line_items {
        sqlx::query(
            r#"
            INSERT INTO purchase_items (id, purchase_id, product_id, quantity_ordered, unit_cost, tax_amount, line_total)
            VALUES ($1, $2, $3, $4, $5, $6, $7)
            "#,
        )
        .bind(item_id)
        .bind(purchase_id)
        .bind(product_id)
        .bind(quantity_ordered)
        .bind(unit_cost)
        .bind(tax_amount)
        .bind(line_total)
        .execute(&mut *tx)
        .await?;

        items.push(PurchaseItem {
            id: *item_id,
            purchase_id,
            product_id: *product_id,
            quantity_ordered: *quantity_ordered,
            quantity_received: 0.0,
            unit_cost: *unit_cost,
            line_total: *line_total,
        });
    }

    // Track the payable on the supplier's account
    sqlx::query(
        "UPDATE suppliers SET outstanding_amount = outstanding_amount + $1, updated_at = now() WHERE id = $2",
    )
    .bind(grand_total)
    .bind(req.supplier_id)
    .execute(&mut *tx)
    .await?;

    // Post the payable to the supplier's running ledger.
    sqlx::query(
        r#"
        INSERT INTO supplier_transactions
            (supplier_id, transaction_type, amount, balance_after, reference_type, reference_id)
        VALUES ($1, 'PURCHASE', $2, (SELECT outstanding_amount FROM suppliers WHERE id = $1), 'PURCHASE', $3)
        "#,
    )
    .bind(req.supplier_id)
    .bind(grand_total)
    .bind(purchase_id)
    .execute(&mut *tx)
    .await?;

    tx.commit().await?;

    publish(&state, "PURCHASE_CREATED", serde_json::json!({
        "purchase_id": purchase_id,
        "purchase_no": req.purchase_no,
        "supplier_id": req.supplier_id,
        "grand_total": grand_total,
    }));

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
    auth: crate::middleware::auth_guard::AuthUser,
    Path(id): Path<Uuid>,
    body: Option<Json<ReceivePurchaseRequest>>,
) -> Result<Json<ApiResponse<serde_json::Value>>, AppError> {
    let pool = require_pool(&state.pool)?;
    let performed_by = Uuid::parse_str(&auth.claims.sub).ok();
    let req = body.map(|Json(r)| r).unwrap_or(ReceivePurchaseRequest { batch_assignments: None });
    let assignments: std::collections::HashMap<Uuid, (Option<String>, Option<chrono::NaiveDate>)> =
        req.batch_assignments
            .unwrap_or_default()
            .into_iter()
            .map(|a| (a.purchase_item_id, (a.batch_no, a.expiry_date)))
            .collect();

    let mut tx = pool.begin().await?;

    let items = sqlx::query_as::<_, PurchaseItem>(
        "SELECT id, purchase_id, product_id, quantity_ordered, quantity_received, unit_cost, line_total FROM purchase_items WHERE purchase_id = $1",
    )
    .bind(id)
    .fetch_all(&mut *tx)
    .await?;

    let mut stock_updates: Vec<(Uuid, f64)> = Vec::new();

    for item in &items {
        if item.quantity_received >= item.quantity_ordered {
            continue;
        }

        let to_receive = item.quantity_ordered - item.quantity_received;

        // Add to inventory atomically
        let new_stock: Option<f64> = sqlx::query_scalar(
            "UPDATE products SET stock_quantity = stock_quantity + $1 WHERE id = $2 RETURNING stock_quantity",
        )
        .bind(to_receive)
        .bind(item.product_id)
        .fetch_optional(&mut *tx)
        .await?;

        if let Some(new_stock) = new_stock {
            stock_updates.push((item.product_id, new_stock));
        }

        sqlx::query("UPDATE purchase_items SET quantity_received = quantity_ordered WHERE id = $1")
            .bind(item.id)
            .execute(&mut *tx)
            .await?;

        // Inventory ledger entry — always records WHO performed the receipt.
        sqlx::query(
            r#"
            INSERT INTO inventory_transactions
                (product_id, transaction_type, reference_type, reference_id, quantity_change, quantity_before, quantity_after, performed_by)
            SELECT id, 'PURCHASE', 'PURCHASE', $1, $2, stock_quantity - $2, stock_quantity, $4
            FROM products WHERE id = $3
            "#,
        )
        .bind(id)
        .bind(to_receive)
        .bind(item.product_id)
        .bind(performed_by)
        .execute(&mut *tx)
        .await?;

        // Create the batch/lot lane so future sales can deduct FEFO.
        let (batch_no, expiry_date) = assignments
            .get(&item.id)
            .cloned()
            .unwrap_or((None, None));
        let batch_no = batch_no.unwrap_or_else(|| {
            format!("BAT-{}", &Uuid::new_v4().simple().to_string()[..8].to_uppercase())
        });

        sqlx::query(
            r#"
            INSERT INTO inventory_batches (product_id, batch_no, quantity_on_hand, mrp, cost_price, expiry_date)
            SELECT $1, $2, $3, COALESCE(p.mrp, $4), $4, $5
            FROM products p WHERE p.id = $1
            "#,
        )
        .bind(item.product_id)
        .bind(&batch_no)
        .bind(to_receive)
        .bind(item.unit_cost)
        .bind(expiry_date)
        .execute(&mut *tx)
        .await?;

        // Keep the PO line's batch metadata for reference.
        sqlx::query("UPDATE purchase_items SET batch_no = $2, expiry_date = $3 WHERE id = $1")
            .bind(item.id)
            .bind(&batch_no)
            .bind(expiry_date)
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

    publish(&state, "PURCHASE_RECEIVED", serde_json::json!({
        "purchase_id": id,
        "items_received": items.len(),
    }));

    for (product_id, new_stock) in stock_updates {
        publish(&state, "STOCK_UPDATED", serde_json::json!({
            "product_id": product_id,
            "new_stock": new_stock,
        }));
    }

    Ok(ApiResponse::ok(serde_json::json!({
        "purchase_id": id,
        "status": "RECEIVED",
        "items_received": items.len(),
    })))
}
