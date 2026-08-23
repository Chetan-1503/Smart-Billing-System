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
        .route("/reports/profit", get(profit_report))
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
    pub stock_quantity: i32,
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
