use std::sync::Arc;

use axum::{
    extract::{Query, State},
    routing::get,
    Json, Router,
};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;

use crate::common::errors::{require_pool, AppError};
use crate::common::response::ApiResponse;
use crate::config::AppState;

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/reports/sales", get(sales_report))
        .route("/reports/inventory", get(inventory_report))
        .route("/reports/expiry", get(expiry_report))
        .route("/reports/profit", get(profit_report))
        .route("/reports/ledger", get(ledger_report))
        .route("/reports/batches", get(batches_report))
}

#[derive(Debug, Deserialize)]
pub struct DateRangeQuery {
    pub from: Option<String>,
    pub to: Option<String>,
    pub limit: Option<i64>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct DailySalesRow {
    pub sale_date: chrono::NaiveDate,
    pub total_bills: i64,
    pub total_revenue: f64,
    pub total_discounts: f64,
    pub total_tax: f64,
    pub avg_bill_value: f64,
}

#[derive(Debug, Serialize, FromRow)]
pub struct InventoryReportRow {
    pub product_id: uuid::Uuid,
    pub sku: String,
    pub name: String,
    pub category: Option<String>,
    pub stock_quantity: f64,
    pub min_stock_level: i32,
    pub stock_status: String,
}

#[derive(Debug, Serialize, FromRow)]
pub struct ProfitReportRow {
    pub period: String,
    pub gross_revenue: f64,
    pub total_discounts: f64,
    pub total_tax: f64,
    pub net_revenue: f64,
    pub cost_of_goods: f64,
    pub gross_profit: f64,
    pub operating_expenses: f64,
    pub net_profit: f64,
}

pub async fn sales_report(
    State(state): State<Arc<AppState>>,
    Query(params): Query<DateRangeQuery>,
) -> Result<Json<ApiResponse<Vec<DailySalesRow>>>, AppError> {
    let pool = require_pool(&state.pool)?;

    let rows = sqlx::query_as::<_, DailySalesRow>(
        r#"
        SELECT sale_date, total_bills, total_revenue, total_discounts, total_tax, avg_bill_value
        FROM v_daily_sales
        WHERE ($1::date IS NULL OR sale_date >= $1::date)
          AND ($2::date IS NULL OR sale_date <= $2::date)
        ORDER BY sale_date DESC
        LIMIT $3
        "#,
    )
    .bind(&params.from)
    .bind(&params.to)
    .bind(params.limit.unwrap_or(i64::MAX))
    .fetch_all(pool)
    .await?;

    Ok(ApiResponse::list(rows))
}

pub async fn inventory_report(
    State(state): State<Arc<AppState>>,
) -> Result<Json<ApiResponse<Vec<InventoryReportRow>>>, AppError> {
    let pool = require_pool(&state.pool)?;

    let rows = sqlx::query_as::<_, InventoryReportRow>(
        r#"
        SELECT id AS product_id, sku, name, category, stock_quantity, min_stock_level, stock_status
        FROM v_product_stock
        ORDER BY stock_quantity ASC
        "#,
    )
    .fetch_all(pool)
    .await?;

    Ok(ApiResponse::list(rows))
}

#[derive(Debug, Deserialize)]
pub struct ExpiryQuery {
    /// Alert window in days (default 10 — alert before expiry).
    pub days: Option<i32>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct ExpiryRow {
    pub product_id: uuid::Uuid,
    pub name: String,
    pub sku: String,
    pub batch_no: String,
    pub expiry_date: chrono::NaiveDate,
    pub quantity_on_hand: f64,
    pub mrp: f64,
    /// Negative = already expired.
    pub days_left: i32,
}

/// Batches expiring within `days` (default 10) — includes already-expired stock.
pub async fn expiry_report(
    State(state): State<Arc<AppState>>,
    Query(params): Query<ExpiryQuery>,
) -> Result<Json<ApiResponse<Vec<ExpiryRow>>>, AppError> {
    let pool = require_pool(&state.pool)?;
    let window = params.days.unwrap_or(10).clamp(0, 365);

    let rows = sqlx::query_as::<_, ExpiryRow>(
        r#"
        SELECT p.id AS product_id, p.name, p.sku, b.batch_no, b.expiry_date,
               b.quantity_on_hand, b.mrp,
               (b.expiry_date - CURRENT_DATE)::int AS days_left
        FROM inventory_batches b
        JOIN products p ON p.id = b.product_id
        WHERE b.expiry_date IS NOT NULL
          AND b.quantity_on_hand > 0
          AND b.expiry_date <= CURRENT_DATE + ($1::int)
        ORDER BY b.expiry_date ASC
        LIMIT 200
        "#,
    )
    .bind(window)
    .fetch_all(pool)
    .await?;

    Ok(ApiResponse::list(rows))
}

pub async fn profit_report(
    State(state): State<Arc<AppState>>,
    Query(params): Query<DateRangeQuery>,
) -> Result<Json<ApiResponse<Vec<ProfitReportRow>>>, AppError> {
    let pool = require_pool(&state.pool)?;

    let rows = sqlx::query_as::<_, ProfitReportRow>(
        r#"
        WITH grouped AS (
            SELECT
                TO_CHAR(s.created_at, 'YYYY-MM') AS period,
                SUM(s.subtotal) AS gross_revenue,
                SUM(s.discount_amount) AS total_discounts,
                SUM(s.tax_amount) AS total_tax,
                SUM(si.quantity * p.cost_price) AS cost_of_goods
            FROM sales s
            JOIN sale_items si ON si.sale_id = s.id
            JOIN products p ON p.sku = si.sku
            WHERE ($1::date IS NULL OR s.created_at >= $1::date)
              AND ($2::date IS NULL OR s.created_at <= ($2::date + INTERVAL '1 day'))
            GROUP BY TO_CHAR(s.created_at, 'YYYY-MM')
        ),
        expenses_by_month AS (
            SELECT
                TO_CHAR(expense_date, 'YYYY-MM') AS period,
                SUM(amount) AS operating_expenses
            FROM expenses
            WHERE ($1::date IS NULL OR expense_date >= $1::date)
              AND ($2::date IS NULL OR expense_date <= $2::date)
            GROUP BY TO_CHAR(expense_date, 'YYYY-MM')
        )
        SELECT
            g.period,
            g.gross_revenue,
            g.total_discounts,
            g.total_tax,
            g.gross_revenue - g.total_discounts + g.total_tax AS net_revenue,
            g.cost_of_goods,
            (g.gross_revenue - g.total_discounts + g.total_tax) - g.cost_of_goods AS gross_profit,
            COALESCE(e.operating_expenses, 0) AS operating_expenses,
            (g.gross_revenue - g.total_discounts + g.total_tax) - g.cost_of_goods
                - COALESCE(e.operating_expenses, 0) AS net_profit
        FROM grouped g
        LEFT JOIN expenses_by_month e ON e.period = g.period
        ORDER BY g.period DESC
        LIMIT $3
        "#,
    )
    .bind(&params.from)
    .bind(&params.to)
    .bind(params.limit.unwrap_or(i64::MAX))
    .fetch_all(pool)
    .await?;

    Ok(ApiResponse::list(rows))
}

#[derive(Debug, Serialize, FromRow)]
pub struct LedgerReportRow {
    pub id: uuid::Uuid,
    pub created_at: chrono::DateTime<chrono::Utc>,
    pub transaction_type: String,
    pub reference_type: String,
    pub reference_id: uuid::Uuid,
    pub product_id: Option<uuid::Uuid>,
    pub sku: String,
    pub product_name: String,
    pub batch_no: Option<String>,
    pub quantity_change: f64,
    pub quantity_before: f64,
    pub quantity_after: f64,
    pub performed_by: Option<String>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct BatchReportRow {
    pub batch_id: uuid::Uuid,
    pub product_id: uuid::Uuid,
    pub sku: String,
    pub product_name: String,
    pub batch_no: String,
    pub quantity_on_hand: f64,
    pub cost_price: Option<f64>,
    pub mrp: Option<f64>,
    pub expiry_date: Option<chrono::NaiveDate>,
    pub days_to_expiry: Option<i64>,
    pub batch_status: String,
}

/// Movement ledger — every stock row ever written, newest first.
pub async fn ledger_report(
    State(state): State<Arc<AppState>>,
    Query(params): Query<DateRangeQuery>,
) -> Result<Json<ApiResponse<Vec<LedgerReportRow>>>, AppError> {
    let pool = require_pool(&state.pool)?;

    let rows = sqlx::query_as::<_, LedgerReportRow>(
        r#"
        SELECT
            it.id,
            it.created_at,
            it.transaction_type,
            COALESCE(it.reference_type, '') AS reference_type,
            it.reference_id,
            it.product_id,
            COALESCE(p.sku, '') AS sku,
            COALESCE(p.name, '') AS product_name,
            b.batch_no,
            it.quantity_change,
            it.quantity_before,
            it.quantity_after,
            u.username AS performed_by
        FROM inventory_transactions it
        LEFT JOIN products p ON p.id = it.product_id
        LEFT JOIN inventory_batches b ON b.id = it.batch_id
        LEFT JOIN users u ON u.id = it.performed_by
        WHERE ($1::date IS NULL OR it.created_at::date >= $1::date)
          AND ($2::date IS NULL OR it.created_at::date <= $2::date)
        ORDER BY it.created_at DESC
        LIMIT $3
        "#,
    )
    .bind(&params.from)
    .bind(&params.to)
    .bind(params.limit.unwrap_or(500).min(5000))
    .fetch_all(pool)
    .await?;

    Ok(ApiResponse::list(rows))
}

/// Batch/lot report — live lane balances with expiry-aware status.
pub async fn batches_report(
    State(state): State<Arc<AppState>>,
    Query(params): Query<DateRangeQuery>,
) -> Result<Json<ApiResponse<Vec<BatchReportRow>>>, AppError> {
    let pool = require_pool(&state.pool)?;

    let rows = sqlx::query_as::<_, BatchReportRow>(
        r#"
        SELECT
            b.id AS batch_id,
            b.product_id,
            COALESCE(p.sku, '') AS sku,
            COALESCE(p.name, '') AS product_name,
            COALESCE(b.batch_no, '') AS batch_no,
            b.quantity_on_hand,
            b.cost_price,
            b.mrp,
            b.expiry_date,
            CASE WHEN b.expiry_date IS NOT NULL
                 THEN (b.expiry_date - CURRENT_DATE)::bigint ELSE NULL END AS days_to_expiry,
            CASE
                WHEN b.quantity_on_hand <= 0 THEN 'EMPTY'
                WHEN b.expiry_date IS NULL THEN 'VALID'
                WHEN b.expiry_date < CURRENT_DATE THEN 'EXPIRED'
                WHEN b.expiry_date <= CURRENT_DATE + 30 THEN 'EXPIRING_SOON'
                ELSE 'VALID'
            END AS batch_status
        FROM inventory_batches b
        LEFT JOIN products p ON p.id = b.product_id
        WHERE ($1::date IS NULL OR b.created_at::date >= $1::date)
          AND ($2::date IS NULL OR b.created_at::date <= $2::date)
        ORDER BY b.expiry_date ASC NULLS LAST, b.created_at ASC
        LIMIT $3
        "#,
    )
    .bind(&params.from)
    .bind(&params.to)
    .bind(params.limit.unwrap_or(500).min(5000))
    .fetch_all(pool)
    .await?;

    Ok(ApiResponse::list(rows))
}
