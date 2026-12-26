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

use crate::auth::hash_password;

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/users", get(list_users).post(create_user))
        .route("/users/{id}", get(get_user).put(update_user))
}

#[derive(Debug, Serialize, FromRow)]
pub struct User {
    pub id: Uuid,
    pub username: String,
    pub full_name: Option<String>,
    pub email: Option<String>,
    pub phone: Option<String>,
    pub role: String,
    pub store_id: Option<Uuid>,
    pub is_active: bool,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize)]
pub struct CreateUserRequest {
    pub username: String,
    pub password: String,
    pub full_name: Option<String>,
    pub email: Option<String>,
    pub phone: Option<String>,
    pub role: Option<String>,
    pub store_id: Option<Uuid>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateUserRequest {
    pub full_name: Option<String>,
    pub email: Option<String>,
    pub phone: Option<String>,
    pub role: Option<String>,
    pub store_id: Option<Uuid>,
    pub is_active: Option<bool>,
    pub password: Option<String>,
}

const USER_COLUMNS: &str = "id, username, full_name, email, phone, role, store_id, is_active, created_at";

pub async fn list_users(
    State(state): State<Arc<AppState>>,
) -> Result<Json<ApiResponse<Vec<User>>>, AppError> {
    let pool = require_pool(&state.pool)?;

    let users = sqlx::query_as::<_, User>(&format!(
        "SELECT {USER_COLUMNS} FROM users WHERE role <> 'SYSTEM' ORDER BY username ASC"
    ))
    .fetch_all(pool)
    .await?;

    Ok(ApiResponse::list(users))
}

pub async fn get_user(
    State(state): State<Arc<AppState>>,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<User>>, AppError> {
    let pool = require_pool(&state.pool)?;

    let user = sqlx::query_as::<_, User>(&format!(
        "SELECT {USER_COLUMNS} FROM users WHERE id = $1"
    ))
    .bind(id)
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| AppError::NotFound("User not found".to_string()))?;

    Ok(ApiResponse::ok(user))
}

pub async fn create_user(
    State(state): State<Arc<AppState>>,
    Json(req): Json<CreateUserRequest>,
) -> Result<Json<ApiResponse<User>>, AppError> {
    let pool = require_pool(&state.pool)?;

    if req.username.trim().is_empty() || req.password.is_empty() {
        return Err(AppError::BadRequest("Username and password are required".to_string()));
    }

    let password_hash = hash_password(&req.password)?;
    let role = req.role.unwrap_or_else(|| "CASHIER".to_string());

    // Reject unknown roles early: a role with no matching row would
    // create a user who can sign in but do nothing.
    let role_id: Option<Uuid> = sqlx::query_scalar(
        "SELECT id FROM roles WHERE upper(name) = upper($1)",
    )
    .bind(&role)
    .fetch_optional(pool)
    .await?;
    if role_id.is_none() {
        return Err(AppError::ValidationError(format!("Unknown role: {role}")));
    }

    let user = sqlx::query_as::<_, User>(&format!(
        r#"
        INSERT INTO users (username, password_hash, full_name, email, phone, role, role_id, store_id, is_active)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, TRUE)
        RETURNING {USER_COLUMNS}
        "#
    ))
    .bind(&req.username)
    .bind(password_hash)
    .bind(&req.full_name)
    .bind(&req.email)
    .bind(&req.phone)
    .bind(role)
    .bind(role_id)
    .bind(req.store_id)
    .fetch_one(pool)
    .await?;

    Ok(ApiResponse::ok_with_message(user, "User created"))
}

pub async fn update_user(
    State(state): State<Arc<AppState>>,
    Path(id): Path<Uuid>,
    Json(req): Json<UpdateUserRequest>,
) -> Result<Json<ApiResponse<User>>, AppError> {
    let pool = require_pool(&state.pool)?;

    let mut updates: Vec<String> = Vec::new();
    let mut idx = 2usize;

    if let Some(new_role) = &req.role {
        // Reject unknown roles early: a role with no matching row would yield
        // a user who can sign in but do nothing.
        let exists: Option<Uuid> =
            sqlx::query_scalar("SELECT id FROM roles WHERE upper(name) = upper($1)")
                .bind(new_role)
                .fetch_optional(pool)
                .await?;
        if exists.is_none() {
            return Err(AppError::ValidationError(format!("Unknown role: {new_role}")));
        }
    }

    if req.full_name.is_some() {
        updates.push(format!("full_name = ${idx}"));
        idx += 1;
    }
    if req.email.is_some() {
        updates.push(format!("email = ${idx}"));
        idx += 1;
    }
    if req.phone.is_some() {
        updates.push(format!("phone = ${idx}"));
        idx += 1;
    }
    if req.role.is_some() {
        // Keep role_id in lockstep with the role text — the permission join
        // matches on either, so letting them drift silently preserves the
        // OLD role's permissions.
        updates.push(format!(
            "role = ${idx}, role_id = (SELECT id FROM roles WHERE upper(name) = upper(${idx}))"
        ));
        idx += 1;
    }
    if req.store_id.is_some() {
        updates.push(format!("store_id = ${idx}"));
        idx += 1;
    }
    if req.is_active.is_some() {
        updates.push(format!("is_active = ${idx}"));
        idx += 1;
    }

    if updates.is_empty() && req.password.is_none() {
        return Err(AppError::BadRequest("No fields to update".to_string()));
    }

    if let Some(password) = &req.password {
        let hash = hash_password(password)?;
        updates.push(format!("password_hash = ${idx}"));
        let query = format!(
            "UPDATE users SET {} WHERE id = $1 RETURNING {}",
            updates.join(", "),
            USER_COLUMNS
        );
        let mut qb = sqlx::query_as::<_, User>(&query).bind(id);
        if let Some(v) = &req.full_name { qb = qb.bind(v); }
        if let Some(v) = &req.email { qb = qb.bind(v); }
        if let Some(v) = &req.phone { qb = qb.bind(v); }
        if let Some(v) = &req.role { qb = qb.bind(v); }
        if let Some(v) = &req.store_id { qb = qb.bind(v); }
        if let Some(v) = &req.is_active { qb = qb.bind(v); }
        qb = qb.bind(hash);
        let user = qb.fetch_one(pool).await?;
        crate::middleware::rbac::invalidate_user(&id.to_string()).await;
        crate::auth::revoke_sessions(pool, id).await?;
        return Ok(ApiResponse::ok_with_message(user, "User updated"));
    }

    let query = format!(
        "UPDATE users SET {} WHERE id = $1 RETURNING {}",
        updates.join(", "),
        USER_COLUMNS
    );
    let mut qb = sqlx::query_as::<_, User>(&query).bind(id);
    if let Some(v) = &req.full_name { qb = qb.bind(v); }
    if let Some(v) = &req.email { qb = qb.bind(v); }
    if let Some(v) = &req.phone { qb = qb.bind(v); }
    if let Some(v) = &req.role { qb = qb.bind(v); }
    if let Some(v) = &req.store_id { qb = qb.bind(v); }
    if let Some(v) = &req.is_active { qb = qb.bind(v); }

    let user = qb.fetch_one(pool).await?;

    // Role/permission changes must reach the RBAC cache immediately.
    crate::middleware::rbac::invalidate_user(&id.to_string()).await;
    if req.is_active == Some(false) {
        crate::auth::revoke_sessions(pool, id).await?;
    }

    Ok(ApiResponse::ok_with_message(user, "User updated"))
}
