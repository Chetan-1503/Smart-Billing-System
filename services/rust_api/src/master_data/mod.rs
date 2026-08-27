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

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        // Categories
        .route("/categories", get(list_categories).post(create_category))
        .route("/categories/{id}", get(get_category).put(update_category).delete(delete_category))
        // Brands
        .route("/brands", get(list_brands).post(create_brand))
        .route("/brands/{id}", get(get_brand).put(update_brand).delete(delete_brand))
        // Units
        .route("/units", get(list_units).post(create_unit))
        .route("/units/{id}", get(get_unit).put(update_unit).delete(delete_unit))
        // Taxes
        .route("/taxes", get(list_taxes).post(create_tax))
        .route("/taxes/{id}", get(get_tax).put(update_tax).delete(delete_tax))
}

// ═════════════════════════════════════════════════════════════════════════════
// CATEGORIES
// ═════════════════════════════════════════════════════════════════════════════

#[derive(Debug, Serialize, Deserialize, Clone, FromRow)]
pub struct Category {
    pub id: Uuid,
    pub name: String,
    pub parent_id: Option<Uuid>,
    pub description: Option<String>,
    pub is_active: bool,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize)]
pub struct CreateCategoryRequest {
    pub name: String,
    pub parent_id: Option<Uuid>,
    pub description: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateCategoryRequest {
    pub name: Option<String>,
    pub parent_id: Option<Uuid>,
    pub description: Option<String>,
    pub is_active: Option<bool>,
}

const CATEGORY_COLUMNS: &str = "id, name, parent_id, description, is_active, created_at";

pub async fn list_categories(
    State(state): State<Arc<AppState>>,
) -> Result<Json<ApiResponse<Vec<Category>>>, AppError> {
    let pool = require_pool(&state.pool)?;
    let rows = sqlx::query_as::<_, Category>(&format!(
        "SELECT {CATEGORY_COLUMNS} FROM categories ORDER BY name ASC"
    ))
    .fetch_all(pool)
    .await?;
    Ok(ApiResponse::list(rows))
}

pub async fn get_category(
    State(state): State<Arc<AppState>>,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<Category>>, AppError> {
    let pool = require_pool(&state.pool)?;
    let row = sqlx::query_as::<_, Category>(&format!(
        "SELECT {CATEGORY_COLUMNS} FROM categories WHERE id = $1"
    ))
    .bind(id)
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| AppError::NotFound("Category not found".to_string()))?;
    Ok(ApiResponse::ok(row))
}

pub async fn create_category(
    State(state): State<Arc<AppState>>,
    Json(req): Json<CreateCategoryRequest>,
) -> Result<Json<ApiResponse<Category>>, AppError> {
    let pool = require_pool(&state.pool)?;
    let name = req.name.trim().to_string();
    if name.is_empty() {
        return Err(AppError::ValidationError("Category name is required".into()));
    }
    let row = sqlx::query_as::<_, Category>(&format!(
        r#"INSERT INTO categories (name, parent_id, description, is_active) VALUES ($1, $2, $3, TRUE) RETURNING {CATEGORY_COLUMNS}"#
    ))
    .bind(&name)
    .bind(req.parent_id)
    .bind(&req.description)
    .fetch_one(pool)
    .await
    .map_err(|e| {
        if let sqlx::Error::Database(ref db) = e {
            if db.constraint().unwrap_or("").contains("unique") {
                return AppError::Conflict(format!("Category '{}' already exists", name));
            }
        }
        AppError::Internal(format!("Failed to create category: {}", e))
    })?;
    Ok(ApiResponse::ok_with_message(row, "Category created"))
}

pub async fn update_category(
    State(state): State<Arc<AppState>>,
    Path(id): Path<Uuid>,
    Json(req): Json<UpdateCategoryRequest>,
) -> Result<Json<ApiResponse<Category>>, AppError> {
    let pool = require_pool(&state.pool)?;
    let row = sqlx::query_as::<_, Category>(&format!(
        r#"UPDATE categories SET name = COALESCE($2, name), parent_id = COALESCE($3, parent_id), description = COALESCE($4, description), is_active = COALESCE($5, is_active) WHERE id = $1 RETURNING {CATEGORY_COLUMNS}"#
    ))
    .bind(id)
    .bind(&req.name)
    .bind(req.parent_id)
    .bind(&req.description)
    .bind(req.is_active)
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| AppError::NotFound("Category not found".to_string()))?;
    Ok(ApiResponse::ok_with_message(row, "Category updated"))
}

pub async fn delete_category(
    State(state): State<Arc<AppState>>,
    Path(id): Path<Uuid>,
) -> Result<Json<serde_json::Value>, AppError> {
    let pool = require_pool(&state.pool)?;
    let result = sqlx::query("UPDATE categories SET is_active = FALSE WHERE id = $1")
        .bind(id)
        .execute(pool)
        .await?;
    if result.rows_affected() == 0 {
        return Err(AppError::NotFound("Category not found".to_string()));
    }
    Ok(crate::common::response::ok_message("Category deactivated"))
}

// ═════════════════════════════════════════════════════════════════════════════
// BRANDS
// ═════════════════════════════════════════════════════════════════════════════

#[derive(Debug, Serialize, Deserialize, Clone, FromRow)]
pub struct Brand {
    pub id: Uuid,
    pub name: String,
    pub description: Option<String>,
    pub is_active: bool,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize)]
pub struct CreateBrandRequest {
    pub name: String,
    pub description: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateBrandRequest {
    pub name: Option<String>,
    pub description: Option<String>,
    pub is_active: Option<bool>,
}

const BRAND_COLUMNS: &str = "id, name, description, is_active, created_at";

pub async fn list_brands(
    State(state): State<Arc<AppState>>,
) -> Result<Json<ApiResponse<Vec<Brand>>>, AppError> {
    let pool = require_pool(&state.pool)?;
    let rows = sqlx::query_as::<_, Brand>(&format!(
        "SELECT {BRAND_COLUMNS} FROM brands ORDER BY name ASC"
    ))
    .fetch_all(pool)
    .await?;
    Ok(ApiResponse::list(rows))
}

pub async fn get_brand(
    State(state): State<Arc<AppState>>,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<Brand>>, AppError> {
    let pool = require_pool(&state.pool)?;
    let row = sqlx::query_as::<_, Brand>(&format!(
        "SELECT {BRAND_COLUMNS} FROM brands WHERE id = $1"
    ))
    .bind(id)
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| AppError::NotFound("Brand not found".to_string()))?;
    Ok(ApiResponse::ok(row))
}

pub async fn create_brand(
    State(state): State<Arc<AppState>>,
    Json(req): Json<CreateBrandRequest>,
) -> Result<Json<ApiResponse<Brand>>, AppError> {
    let pool = require_pool(&state.pool)?;
    let name = req.name.trim().to_string();
    if name.is_empty() {
        return Err(AppError::ValidationError("Brand name is required".into()));
    }
    let row = sqlx::query_as::<_, Brand>(&format!(
        r#"INSERT INTO brands (name, description, is_active) VALUES ($1, $2, TRUE) RETURNING {BRAND_COLUMNS}"#
    ))
    .bind(&name)
    .bind(&req.description)
    .fetch_one(pool)
    .await
    .map_err(|e| {
        if let sqlx::Error::Database(ref db) = e {
            if db.constraint().unwrap_or("").contains("unique") {
                return AppError::Conflict(format!("Brand '{}' already exists", name));
            }
        }
        AppError::Internal(format!("Failed to create brand: {}", e))
    })?;
    Ok(ApiResponse::ok_with_message(row, "Brand created"))
}

pub async fn update_brand(
    State(state): State<Arc<AppState>>,
    Path(id): Path<Uuid>,
    Json(req): Json<UpdateBrandRequest>,
) -> Result<Json<ApiResponse<Brand>>, AppError> {
    let pool = require_pool(&state.pool)?;
    let row = sqlx::query_as::<_, Brand>(&format!(
        r#"UPDATE brands SET name = COALESCE($2, name), description = COALESCE($3, description), is_active = COALESCE($4, is_active) WHERE id = $1 RETURNING {BRAND_COLUMNS}"#
    ))
    .bind(id)
    .bind(&req.name)
    .bind(&req.description)
    .bind(req.is_active)
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| AppError::NotFound("Brand not found".to_string()))?;
    Ok(ApiResponse::ok_with_message(row, "Brand updated"))
}

pub async fn delete_brand(
    State(state): State<Arc<AppState>>,
    Path(id): Path<Uuid>,
) -> Result<Json<serde_json::Value>, AppError> {
    let pool = require_pool(&state.pool)?;
    let result = sqlx::query("UPDATE brands SET is_active = FALSE WHERE id = $1")
        .bind(id)
        .execute(pool)
        .await?;
    if result.rows_affected() == 0 {
        return Err(AppError::NotFound("Brand not found".to_string()));
    }
    Ok(crate::common::response::ok_message("Brand deactivated"))
}

// ═════════════════════════════════════════════════════════════════════════════
// UNITS
// ═════════════════════════════════════════════════════════════════════════════

#[derive(Debug, Serialize, Deserialize, Clone, FromRow)]
pub struct Unit {
    pub id: Uuid,
    pub name: String,
    pub abbreviation: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize)]
pub struct CreateUnitRequest {
    pub name: String,
    pub abbreviation: String,
}

#[derive(Debug, Deserialize)]
pub struct UpdateUnitRequest {
    pub name: Option<String>,
    pub abbreviation: Option<String>,
}

const UNIT_COLUMNS: &str = "id, name, abbreviation, created_at";

pub async fn list_units(
    State(state): State<Arc<AppState>>,
) -> Result<Json<ApiResponse<Vec<Unit>>>, AppError> {
    let pool = require_pool(&state.pool)?;
    let rows = sqlx::query_as::<_, Unit>(&format!(
        "SELECT {UNIT_COLUMNS} FROM units ORDER BY name ASC"
    ))
    .fetch_all(pool)
    .await?;
    Ok(ApiResponse::list(rows))
}

pub async fn get_unit(
    State(state): State<Arc<AppState>>,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<Unit>>, AppError> {
    let pool = require_pool(&state.pool)?;
    let row = sqlx::query_as::<_, Unit>(&format!(
        "SELECT {UNIT_COLUMNS} FROM units WHERE id = $1"
    ))
    .bind(id)
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| AppError::NotFound("Unit not found".to_string()))?;
    Ok(ApiResponse::ok(row))
}

pub async fn create_unit(
    State(state): State<Arc<AppState>>,
    Json(req): Json<CreateUnitRequest>,
) -> Result<Json<ApiResponse<Unit>>, AppError> {
    let pool = require_pool(&state.pool)?;
    let name = req.name.trim().to_string();
    let abbreviation = req.abbreviation.trim().to_string();
    if name.is_empty() || abbreviation.is_empty() {
        return Err(AppError::ValidationError("Name and abbreviation are required".into()));
    }
    let row = sqlx::query_as::<_, Unit>(&format!(
        r#"INSERT INTO units (name, abbreviation) VALUES ($1, $2) RETURNING {UNIT_COLUMNS}"#
    ))
    .bind(&name)
    .bind(&abbreviation)
    .fetch_one(pool)
    .await
    .map_err(|e| {
        if let sqlx::Error::Database(ref db) = e {
            if db.constraint().unwrap_or("").contains("unique") {
                return AppError::Conflict(format!("Unit '{}' or abbreviation '{}' already exists", name, abbreviation));
            }
        }
        AppError::Internal(format!("Failed to create unit: {}", e))
    })?;
    Ok(ApiResponse::ok_with_message(row, "Unit created"))
}

pub async fn update_unit(
    State(state): State<Arc<AppState>>,
    Path(id): Path<Uuid>,
    Json(req): Json<UpdateUnitRequest>,
) -> Result<Json<ApiResponse<Unit>>, AppError> {
    let pool = require_pool(&state.pool)?;
    let row = sqlx::query_as::<_, Unit>(&format!(
        r#"UPDATE units SET name = COALESCE($2, name), abbreviation = COALESCE($3, abbreviation) WHERE id = $1 RETURNING {UNIT_COLUMNS}"#
    ))
    .bind(id)
    .bind(&req.name)
    .bind(&req.abbreviation)
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| AppError::NotFound("Unit not found".to_string()))?;
    Ok(ApiResponse::ok_with_message(row, "Unit updated"))
}

pub async fn delete_unit(
    State(state): State<Arc<AppState>>,
    Path(id): Path<Uuid>,
) -> Result<Json<serde_json::Value>, AppError> {
    let pool = require_pool(&state.pool)?;
    let result = sqlx::query("DELETE FROM units WHERE id = $1")
        .bind(id)
        .execute(pool)
        .await?;
    if result.rows_affected() == 0 {
        return Err(AppError::NotFound("Unit not found".to_string()));
    }
    Ok(crate::common::response::ok_message("Unit deleted"))
}

// ═════════════════════════════════════════════════════════════════════════════
// TAXES
// ═════════════════════════════════════════════════════════════════════════════

#[derive(Debug, Serialize, Deserialize, Clone, FromRow)]
pub struct Tax {
    pub id: Uuid,
    pub name: String,
    pub hsn_code: Option<String>,
    pub cgst_rate: f64,
    pub sgst_rate: f64,
    pub igst_rate: f64,
    pub cess_rate: f64,
    pub is_active: bool,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize)]
pub struct CreateTaxRequest {
    pub name: String,
    pub hsn_code: Option<String>,
    pub cgst_rate: f64,
    pub sgst_rate: f64,
    pub igst_rate: Option<f64>,
    pub cess_rate: Option<f64>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateTaxRequest {
    pub name: Option<String>,
    pub hsn_code: Option<String>,
    pub cgst_rate: Option<f64>,
    pub sgst_rate: Option<f64>,
    pub igst_rate: Option<f64>,
    pub cess_rate: Option<f64>,
    pub is_active: Option<bool>,
}

const TAX_COLUMNS: &str = "id, name, hsn_code, cgst_rate, sgst_rate, igst_rate, cess_rate, is_active, created_at";

pub async fn list_taxes(
    State(state): State<Arc<AppState>>,
) -> Result<Json<ApiResponse<Vec<Tax>>>, AppError> {
    let pool = require_pool(&state.pool)?;
    let rows = sqlx::query_as::<_, Tax>(&format!(
        "SELECT {TAX_COLUMNS} FROM taxes ORDER BY name ASC"
    ))
    .fetch_all(pool)
    .await?;
    Ok(ApiResponse::list(rows))
}

pub async fn get_tax(
    State(state): State<Arc<AppState>>,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<Tax>>, AppError> {
    let pool = require_pool(&state.pool)?;
    let row = sqlx::query_as::<_, Tax>(&format!(
        "SELECT {TAX_COLUMNS} FROM taxes WHERE id = $1"
    ))
    .bind(id)
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| AppError::NotFound("Tax not found".to_string()))?;
    Ok(ApiResponse::ok(row))
}

pub async fn create_tax(
    State(state): State<Arc<AppState>>,
    Json(req): Json<CreateTaxRequest>,
) -> Result<Json<ApiResponse<Tax>>, AppError> {
    let pool = require_pool(&state.pool)?;
    let name = req.name.trim().to_string();
    if name.is_empty() {
        return Err(AppError::ValidationError("Tax name is required".into()));
    }
    let row = sqlx::query_as::<_, Tax>(&format!(
        r#"INSERT INTO taxes (name, hsn_code, cgst_rate, sgst_rate, igst_rate, cess_rate, is_active) VALUES ($1, $2, $3, $4, $5, $6, TRUE) RETURNING {TAX_COLUMNS}"#
    ))
    .bind(&name)
    .bind(&req.hsn_code)
    .bind(req.cgst_rate)
    .bind(req.sgst_rate)
    .bind(req.igst_rate.unwrap_or(0.0))
    .bind(req.cess_rate.unwrap_or(0.0))
    .fetch_one(pool)
    .await?;
    Ok(ApiResponse::ok_with_message(row, "Tax created"))
}

pub async fn update_tax(
    State(state): State<Arc<AppState>>,
    Path(id): Path<Uuid>,
    Json(req): Json<UpdateTaxRequest>,
) -> Result<Json<ApiResponse<Tax>>, AppError> {
    let pool = require_pool(&state.pool)?;
    let row = sqlx::query_as::<_, Tax>(&format!(
        r#"UPDATE taxes SET name = COALESCE($2, name), hsn_code = COALESCE($3, hsn_code), cgst_rate = COALESCE($4, cgst_rate), sgst_rate = COALESCE($5, sgst_rate), igst_rate = COALESCE($6, igst_rate), cess_rate = COALESCE($7, cess_rate), is_active = COALESCE($8, is_active) WHERE id = $1 RETURNING {TAX_COLUMNS}"#
    ))
    .bind(id)
    .bind(&req.name)
    .bind(&req.hsn_code)
    .bind(req.cgst_rate)
    .bind(req.sgst_rate)
    .bind(req.igst_rate)
    .bind(req.cess_rate)
    .bind(req.is_active)
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| AppError::NotFound("Tax not found".to_string()))?;
    Ok(ApiResponse::ok_with_message(row, "Tax updated"))
}

pub async fn delete_tax(
    State(state): State<Arc<AppState>>,
    Path(id): Path<Uuid>,
) -> Result<Json<serde_json::Value>, AppError> {
    let pool = require_pool(&state.pool)?;
    let result = sqlx::query("UPDATE taxes SET is_active = FALSE WHERE id = $1")
        .bind(id)
        .execute(pool)
        .await?;
    if result.rows_affected() == 0 {
        return Err(AppError::NotFound("Tax not found".to_string()));
    }
    Ok(crate::common::response::ok_message("Tax deactivated"))
}
