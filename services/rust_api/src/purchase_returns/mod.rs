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
use crate::middleware::auth_guard::AuthUser;
use crate::realtime::publish;

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/purchase-returns", get(list_purchase_returns).post(create_purchase_return))
        .route("/purchase-returns/{id}", get(get_purchase_return))
}

#[derive(Debug, Serialize, FromRow)]
pub struct PurchaseReturn {
    pub id: Uuid,
    pub return_no: String,
    pub purchase_id: Uuid,
    pub supplier_id: Uuid,
    pub return_type: String,
    pub grand_total: f64,
    pub reason: Option<String>,
    pub processed_by: Option<Uuid>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct PurchaseReturnItem {
    pub id: Uuid,
    pub purchase_return_id: Uuid,
    pub purchase_item_id: Option<Uuid>,
    pub product_id: Uuid,
    pub quantity: f64,
    pub unit_cost: f64,
    pub line_total: f64,
    pub reason: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct PurchaseReturnResponse {
    pub purchase_return: PurchaseReturn,
    pub items: Vec<PurchaseReturnItem>,
}

#[derive(Debug, Deserialize)]
pub struct CreatePurchaseReturnRequest {
    pub purchase_id: Uuid,
    pub supplier_id: Uuid,
    pub store_id: Option<Uuid>,
    pub return_type: Option<String>,
    pub reason: Option<String>,
    pub items: Vec<CreatePurchaseReturnItem>,
}

#[derive(Debug, Deserialize)]
pub struct CreatePurchaseReturnItem {
    pub product_id: Uuid,
    pub purchase_item_id: Option<Uuid>,
    pub quantity: f64,
    pub unit_cost: f64,
    pub reason: Option<String>,
}

pub async fn list_purchase_returns(
    State(state): State<Arc<AppState>>,
) -> Result<Json<ApiResponse<Vec<PurchaseReturn>>>, AppError> {
    let pool = require_pool(&state.pool)?;

    let returns = sqlx::query_as::<_, PurchaseReturn>(
        "SELECT id, return_no, purchase_id, supplier_id, return_type, grand_total::float8 AS grand_total, reason, processed_by, created_at FROM purchase_returns ORDER BY created_at DESC",
    )
    .fetch_all(pool)
    .await?;

    Ok(ApiResponse::list(returns))
}

pub async fn get_purchase_return(
    State(state): State<Arc<AppState>>,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<PurchaseReturnResponse>>, AppError> {
    let pool = require_pool(&state.pool)?;

    let pr = sqlx::query_as::<_, PurchaseReturn>(
        "SELECT id, return_no, purchase_id, supplier_id, return_type, grand_total::float8 AS grand_total, reason, processed_by, created_at FROM purchase_returns WHERE id = $1",
    )
    .bind(id)
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| AppError::NotFound("Purchase return not found".to_string()))?;

    let items = sqlx::query_as::<_, PurchaseReturnItem>(
        "SELECT id, purchase_return_id, purchase_item_id, product_id, quantity, unit_cost::float8 AS unit_cost, line_total::float8 AS line_total, reason FROM purchase_return_items WHERE purchase_return_id = $1",
    )
    .bind(id)
    .fetch_all(pool)
    .await?;

    Ok(ApiResponse::ok(PurchaseReturnResponse { purchase_return: pr, items }))
}

pub async fn create_purchase_return(
    State(state): State<Arc<AppState>>,
    auth: AuthUser,
    Json(req): Json<CreatePurchaseReturnRequest>,
) -> Result<Json<ApiResponse<PurchaseReturnResponse>>, AppError> {
    let pool = require_pool(&state.pool)?;

    if req.items.is_empty() {
        return Err(AppError::BadRequest("Purchase return must contain at least one item".to_string()));
    }

    let mut tx = pool.begin().await?;

    let pr_id = Uuid::new_v4();
    let return_no = format!("PUR-RET-{}", &Uuid::new_v4().simple().to_string()[..10].to_uppercase());
    let return_type = req.return_type.unwrap_or_else(|| "DEFECTIVE".to_string());
    let processed_by = Uuid::parse_str(&auth.claims.sub).ok();

    let mut grand_total: f64 = 0.0;
    let tax_total: f64 = 0.0;
    let mut line_items: Vec<(Uuid, Option<Uuid>, Uuid, f64, f64, f64, Option<String>)> =
        Vec::with_capacity(req.items.len());

    for item in &req.items {
        let line_total = item.quantity * item.unit_cost;
        grand_total += line_total;
        line_items.push((
            Uuid::new_v4(),
            item.purchase_item_id,
            item.product_id,
            item.quantity,
            item.unit_cost,
            line_total,
            item.reason.clone(),
        ));
    }

    sqlx::query(
        r#"
        INSERT INTO purchase_returns (id, return_no, purchase_id, supplier_id, store_id, return_type, subtotal, tax_amount, grand_total, reason, processed_by)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)
        "#,
    )
    .bind(pr_id)
    .bind(&return_no)
    .bind(req.purchase_id)
    .bind(req.supplier_id)
    .bind(req.store_id)
    .bind(&return_type)
    .bind(grand_total)
    .bind(tax_total)
    .bind(grand_total)
    .bind(&req.reason)
    .bind(processed_by)
    .execute(&mut *tx)
    .await?;

    let mut items: Vec<PurchaseReturnItem> = Vec::with_capacity(line_items.len());
    let mut stock_updates: Vec<(Uuid, f64)> = Vec::with_capacity(req.items.len());

    for (item_id, purchase_item_id, product_id, quantity, unit_cost, line_total, reason) in &line_items {
        sqlx::query(
            r#"
            INSERT INTO purchase_return_items (id, purchase_return_id, purchase_item_id, product_id, quantity, unit_cost, line_total, reason)
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
            "#,
        )
        .bind(item_id)
        .bind(pr_id)
        .bind(purchase_item_id)
        .bind(product_id)
        .bind(quantity)
        .bind(unit_cost)
        .bind(line_total)
        .bind(reason)
        .execute(&mut *tx)
        .await?;

        items.push(PurchaseReturnItem {
            id: *item_id,
            purchase_return_id: pr_id,
            purchase_item_id: *purchase_item_id,
            product_id: *product_id,
            quantity: *quantity,
            unit_cost: *unit_cost,
            line_total: *line_total,
            reason: reason.clone(),
        });

        // Deduct returned stock through FEFO batch lanes.
        let (_, new_stock) = crate::inventory::fefo::deduct(
            &mut tx,
            *product_id,
            *quantity,
            "PURCHASE_RETURN",
            "PURCHASE_RETURN",
            pr_id,
            processed_by,
            crate::inventory::fefo::Shortage::RejectAllowExpired,
        )
        .await
        .map_err(|e| {
            if e.contains("insufficient stock") {
                AppError::Conflict(format!(
                    "Insufficient stock for product {} — cannot return {} units",
                    product_id, quantity
                ))
            } else {
                AppError::Internal(e)
            }
        })?;

        stock_updates.push((*product_id, new_stock));
    }

    // Reduce supplier outstanding and post the credit to the running ledger.
    sqlx::query(
        "UPDATE suppliers SET outstanding_amount = GREATEST(0, outstanding_amount - $1), updated_at = now() WHERE id = $2",
    )
    .bind(grand_total)
    .bind(req.supplier_id)
    .execute(&mut *tx)
    .await?;

    sqlx::query(
        r#"
        INSERT INTO supplier_transactions
            (supplier_id, transaction_type, amount, balance_after, reference_type, reference_id)
        VALUES ($1, 'PURCHASE_RETURN', -$2, (SELECT outstanding_amount FROM suppliers WHERE id = $1), 'PURCHASE_RETURN', $3)
        "#,
    )
    .bind(req.supplier_id)
    .bind(grand_total)
    .bind(pr_id)
    .execute(&mut *tx)
    .await?;

    tx.commit().await?;

    publish(&state, "PURCHASE_RETURN_CREATED", serde_json::json!({
        "purchase_return_id": pr_id,
        "return_no": return_no,
        "grand_total": grand_total,
    }));

    for (product_id, new_stock) in stock_updates {
        publish(&state, "STOCK_UPDATED", serde_json::json!({
            "product_id": product_id,
            "new_stock": new_stock,
        }));
    }

    let purchase_return = PurchaseReturn {
        id: pr_id,
        return_no,
        purchase_id: req.purchase_id,
        supplier_id: req.supplier_id,
        return_type,
        grand_total,
        reason: req.reason,
        processed_by,
        created_at: Utc::now(),
    };

    Ok(ApiResponse::ok_with_message(
        PurchaseReturnResponse { purchase_return, items },
        "Purchase return processed",
    ))
}
