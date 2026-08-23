//! Analytics endpoints: product velocity classification and reorder suggestions.
//! The Python service reads `v_fact_sales` directly; these power the dashboard.

use std::sync::Arc;

use axum::{
    extract::State,
    routing::get,
    Json, Router,
};
use serde::Serialize;
use sqlx::FromRow;
use uuid::Uuid;

use crate::common::errors::{require_pool, AppError};
use crate::common::response::ApiResponse;
use crate::config::AppState;

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/analytics/velocity", get(velocity_report))
        .route("/analytics/reorder", get(reorder_suggestions))
}

/// Avg daily units over the trailing window → FAST / MEDIUM / SLOW / DEAD.
#[derive(Debug, Serialize, FromRow)]
pub struct VelocityRow {
    pub product_id: Uuid,
    pub sku: String,
    pub name: String,
    pub category: Option<String>,
    pub stock_quantity: i32,
    pub units_30d: f64,
    pub avg_daily_units: f64,
    pub velocity: String,
}

#[derive(Debug, Serialize, FromRow)]
pub struct ReorderRow {
    pub product_id: Uuid,
    pub sku: String,
    pub name: String,
    pub category: Option<String>,
    pub stock_quantity: i32,
    pub avg_daily_units: f64,
    /// stock / avg daily units; NULL when the item never sells.
    pub days_of_cover: Option<f64>,
    /// 14-day coverage + min-stock buffer − current stock (never negative).
    pub suggested_order_qty: i32,
    pub velocity: String,
}

pub async fn velocity_report(
    State(state): State<Arc<AppState>>,
) -> Result<Json<ApiResponse<Vec<VelocityRow>>>, AppError> {
    let pool = require_pool(&state.pool)?;

    let rows = sqlx::query_as::<_, VelocityRow>(
        r#"
        WITH recent AS (
            SELECT p.id AS product_id,
                   SUM(si.quantity) AS units
            FROM sale_items si
            JOIN sales s ON s.id = si.sale_id
            JOIN products p ON p.sku = si.sku
            WHERE s.created_at >= now() - INTERVAL '30 days'
            GROUP BY p.id
        )
        SELECT
            p.id       AS product_id,
            p.sku,
            p.name,
            c.name     AS category,
            p.stock_quantity,
            COALESCE(r.units, 0)::float8 AS units_30d,
            ROUND((COALESCE(r.units, 0)::float8 / 30.0)::numeric, 3)::float8 AS avg_daily_units,
            CASE
                WHEN COALESCE(r.units, 0) = 0                    THEN 'DEAD'
                WHEN r.units::float8 / 30.0 >= 2.0               THEN 'FAST'
                WHEN r.units::float8 / 30.0 >= 0.5               THEN 'MEDIUM'
                ELSE 'SLOW'
            END AS velocity
        FROM products p
        LEFT JOIN recent r ON r.product_id = p.id
        LEFT JOIN categories c ON c.id = p.category_id
        WHERE p.is_active = TRUE
        ORDER BY units_30d DESC, p.name
        "#,
    )
    .fetch_all(pool)
    .await?;

    Ok(ApiResponse::list(rows))
}

pub async fn reorder_suggestions(
    State(state): State<Arc<AppState>>,
) -> Result<Json<ApiResponse<Vec<ReorderRow>>>, AppError> {
    let pool = require_pool(&state.pool)?;

    // Coverage horizon: 14 days ahead + min-stock safety buffer.
    let rows = sqlx::query_as::<_, ReorderRow>(
        r#"
        WITH recent AS (
            SELECT p.id AS product_id,
                   SUM(si.quantity) AS units
            FROM sale_items si
            JOIN sales s ON s.id = si.sale_id
            JOIN products p ON p.sku = si.sku
            WHERE s.created_at >= now() - INTERVAL '30 days'
            GROUP BY p.id
        ),
        scored AS (
            SELECT
                p.id          AS product_id,
                p.sku,
                p.name,
                c.name        AS category,
                p.stock_quantity,
                p.min_stock_level,
                COALESCE(r.units, 0)::float8 / 30.0 AS avg_daily_units,
                CASE
                    WHEN COALESCE(r.units, 0) = 0          THEN 'DEAD'
                    WHEN r.units::float8 / 30.0 >= 2.0     THEN 'FAST'
                    WHEN r.units::float8 / 30.0 >= 0.5     THEN 'MEDIUM'
                    ELSE 'SLOW'
                END AS velocity
            FROM products p
            LEFT JOIN recent r ON r.product_id = p.id
            LEFT JOIN categories c ON c.id = p.category_id
            WHERE p.is_active = TRUE
        )
        SELECT
            *,
            CASE WHEN avg_daily_units > 0 THEN stock_quantity::float8 / avg_daily_units ELSE NULL END AS days_of_cover,
            GREATEST(
                CEIL(avg_daily_units * 14 + min_stock_level)::int - stock_quantity,
                0
            ) AS suggested_order_qty
        FROM scored
        WHERE avg_daily_units > 0
           OR stock_quantity <= min_stock_level
        ORDER BY days_of_cover ASC NULLS LAST, avg_daily_units DESC
        LIMIT 100
        "#,
    )
    .fetch_all(pool)
    .await?;

    Ok(ApiResponse::list(rows))
}
