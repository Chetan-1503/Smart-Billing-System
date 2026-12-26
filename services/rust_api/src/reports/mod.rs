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
        .route("/reports/gst", get(gst_report))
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
    /// Shelf value of everything sold, GST included.
    pub gross_revenue: f64,
    pub total_discounts: f64,
    pub total_tax: f64,
    /// What the shop keeps: after discounts and without GST.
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
        WITH sold AS (
            -- One row per bill. Joining bill totals to their lines would count
            -- a three-item bill three times.
            SELECT TO_CHAR(s.created_at, 'YYYY-MM') AS period,
                   s.subtotal, s.discount_amount, s.tax_amount, s.grand_total,
                   (SELECT COALESCE(SUM(si.quantity * COALESCE(si.unit_cost, p.cost_price, 0)), 0)
                    FROM sale_items si LEFT JOIN products p ON p.sku = si.sku
                    WHERE si.sale_id = s.id) AS cost
            FROM sales s
            WHERE s.payment_status <> 'REFUNDED'
              AND ($1::date IS NULL OR s.created_at >= $1::date)
              AND ($2::date IS NULL OR s.created_at < $2::date + INTERVAL '1 day')
        ),
        returned AS (
            -- Returns count in the month the goods came back.
            SELECT TO_CHAR(r.created_at, 'YYYY-MM') AS period,
                   r.grand_total, r.tax_refund,
                   (SELECT COALESCE(SUM(ri.quantity * COALESCE(si.unit_cost, p.cost_price, 0)), 0)
                    FROM return_items ri
                    LEFT JOIN sale_items si ON si.id = ri.original_sale_item_id
                    LEFT JOIN products p ON p.id = ri.product_id
                    WHERE ri.return_id = r.id) AS cost
            FROM returns r
            WHERE ($1::date IS NULL OR r.created_at >= $1::date)
              AND ($2::date IS NULL OR r.created_at < $2::date + INTERVAL '1 day')
        ),
        entries AS (
            SELECT period, subtotal AS gross, discount_amount AS discount, tax_amount AS tax,
                   grand_total - tax_amount AS net, cost, 0::float8 AS expense FROM sold
            UNION ALL
            SELECT period, -grand_total, 0, -tax_refund, -(grand_total - tax_refund), -cost, 0 FROM returned
            UNION ALL
            SELECT TO_CHAR(expense_date, 'YYYY-MM'), 0, 0, 0, 0, 0, amount FROM expenses
            WHERE ($1::date IS NULL OR expense_date >= $1::date)
              AND ($2::date IS NULL OR expense_date <= $2::date)
        )
        SELECT period,
               SUM(gross)    AS gross_revenue,
               SUM(discount) AS total_discounts,
               SUM(tax)      AS total_tax,
               SUM(net)      AS net_revenue,
               SUM(cost)     AS cost_of_goods,
               SUM(net) - SUM(cost) AS gross_profit,
               SUM(expense)  AS operating_expenses,
               SUM(net) - SUM(cost) - SUM(expense) AS net_profit
        FROM entries
        GROUP BY period
        ORDER BY period DESC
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
pub struct GstReportRow {
    pub gst_rate: f64,
    pub hsn_code: String,
    pub quantity: f64,
    pub taxable_value: f64,
    pub cgst: f64,
    pub sgst: f64,
    pub total_tax: f64,
    pub invoice_value: f64,
}

/// Sales by GST rate and HSN code, net of returns — the figures a small
/// retailer needs for the B2C and HSN tables of GSTR-1.
pub async fn gst_report(
    State(state): State<Arc<AppState>>,
    Query(params): Query<DateRangeQuery>,
) -> Result<Json<ApiResponse<Vec<GstReportRow>>>, AppError> {
    let pool = require_pool(&state.pool)?;

    let rows = sqlx::query_as::<_, GstReportRow>(
        r#"
        WITH lines AS (
            SELECT si.gst_rate, si.sku, si.quantity, si.line_total
            FROM sale_items si JOIN sales s ON s.id = si.sale_id
            WHERE s.payment_status <> 'REFUNDED'
              AND ($1::date IS NULL OR s.created_at >= $1::date)
              AND ($2::date IS NULL OR s.created_at < $2::date + INTERVAL '1 day')
            UNION ALL
            SELECT si.gst_rate, si.sku, -ri.quantity, -ri.line_total
            FROM return_items ri
            JOIN returns r ON r.id = ri.return_id
            JOIN sale_items si ON si.id = ri.original_sale_item_id
            WHERE ($1::date IS NULL OR r.created_at >= $1::date)
              AND ($2::date IS NULL OR r.created_at < $2::date + INTERVAL '1 day')
        ),
        split AS (
            -- Round per line, exactly like the bill the customer received.
            SELECT l.gst_rate, COALESCE(NULLIF(p.hsn_code, ''), 'Not set') AS hsn_code, l.quantity, l.line_total,
                   ROUND((l.line_total / (1 + l.gst_rate / 100))::numeric, 2)::float8 AS taxable
            FROM lines l LEFT JOIN products p ON p.sku = l.sku
        ),
        taxed AS (
            -- An odd paisa goes to CGST, as on the bill.
            SELECT *, (TRUNC(ROUND(((line_total - taxable) * 100)::numeric) / 2) / 100)::float8 AS sgst FROM split
        )
        SELECT gst_rate, hsn_code,
               SUM(quantity) AS quantity,
               ROUND(SUM(taxable)::numeric, 2)::float8 AS taxable_value,
               ROUND(SUM(line_total - taxable - sgst)::numeric, 2)::float8 AS cgst,
               ROUND(SUM(sgst)::numeric, 2)::float8 AS sgst,
               ROUND(SUM(line_total - taxable)::numeric, 2)::float8 AS total_tax,
               ROUND(SUM(line_total)::numeric, 2)::float8 AS invoice_value
        FROM taxed
        GROUP BY gst_rate, hsn_code
        ORDER BY gst_rate, hsn_code
        "#,
    )
    .bind(&params.from)
    .bind(&params.to)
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
    pub reference_id: Option<uuid::Uuid>,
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
