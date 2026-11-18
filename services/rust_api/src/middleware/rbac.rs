use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use axum::extract::{Request, State};
use axum::http::{header, Method, StatusCode};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use axum::Json;
use jsonwebtoken::{decode, DecodingKey, Validation};
use serde_json::json;
use sqlx::Row;
use tokio::sync::RwLock;

use crate::auth::models::Claims;
use crate::common::errors::AppError;
use crate::config::AppState;

/// Routes that never require a token.
const PUBLIC_PATHS: &[&str] = &["/health", "/auth/login", "/auth/refresh"];

/// (method, path-prefix) -> required permission code.
/// Matched top-down; first hit wins. `*` matches any method.
fn required_permission(method: &Method, path: &str) -> Option<&'static str> {
    let m = method.as_str();

    // Auth endpoints: any valid token is enough.
    if path.starts_with("/auth/") {
        return None;
    }

    match (m, path) {
        (_, p) if p.starts_with("/users") => Some("USER_MANAGE"),

        ("GET" | "HEAD", p) if p.starts_with("/products") => Some("PRODUCT_VIEW"),
        ("POST", p) if p.starts_with("/products") => Some("PRODUCT_CREATE"),
        (_, p) if p.starts_with("/products") => Some("PRODUCT_EDIT"),

        ("GET" | "HEAD", p) if p.starts_with("/inventory") => Some("STOCK_VIEW"),
        (_, p) if p.starts_with("/inventory") => Some("STOCK_ADJUST"),

        ("GET" | "HEAD", p) if p.starts_with("/sales") => Some("BILL_VIEW"),
        ("POST", p) if p.starts_with("/sales") && p.ends_with("/cancel") => Some("BILL_CANCEL"),
        ("POST", p) if p.starts_with("/sales") => Some("BILL_CREATE"),

        ("GET" | "HEAD", p) if p.starts_with("/payments") => Some("PAYMENT_VIEW"),

        ("GET" | "HEAD", p) if p.starts_with("/registers") => Some("REGISTER_VIEW"),
        ("POST", p) if p.starts_with("/registers") && p.ends_with("/reconcile") => Some("RECONCILIATION_MANAGE"),
        ("POST", p) if p.starts_with("/registers") && p.ends_with("/close") => Some("REGISTER_CLOSE"),
        ("POST", p) if p.starts_with("/registers") && p.ends_with("/cash-movements") => Some("CASH_MOVEMENT_MANAGE"),
        ("POST", p) if p.starts_with("/registers") => Some("REGISTER_OPEN"),
        ("GET" | "HEAD", p) if p.starts_with("/registers") => Some("REGISTER_VIEW"),

        ("GET" | "HEAD", p) if p.starts_with("/purchases") => Some("PURCHASE_VIEW"),
        (_, p) if p.starts_with("/purchases") => Some("PURCHASE_RECEIVE"),

        (_, p) if p.starts_with("/purchase-returns") => Some("PURCHASE_RETURN_CREATE"),
        ("GET" | "HEAD", p) if p.starts_with("/purchase-returns") => Some("PURCHASE_RETURN_VIEW"),

        (_, p) if p.starts_with("/suppliers") => Some("SUPPLIER_MANAGE"),
        (_, p) if p.starts_with("/customers") => Some("CUSTOMER_MANAGE"),
        (_, p) if p.starts_with("/returns") => Some("RETURN_CREATE"),

        (_, p) if p.starts_with("/categories") => Some("CATEGORY_MANAGE"),
        (_, p) if p.starts_with("/brands") => Some("BRAND_MANAGE"),
        (_, p) if p.starts_with("/units") => Some("UNIT_MANAGE"),
        (_, p) if p.starts_with("/taxes") => Some("TAX_CONFIGURE"),

        ("GET" | "HEAD", p) if p.starts_with("/products") && p.contains("/barcodes") => Some("PRODUCT_VIEW"),
        (_, p) if p.starts_with("/products") && p.contains("/barcodes") => Some("PRODUCT_EDIT"),

        (_, p) if p.starts_with("/expenses") => Some("EXPENSE_MANAGE"),

        (_, p) if p.starts_with("/reports/profit") => Some("REPORT_PROFIT"),
        (_, p) if p.starts_with("/reports") => Some("REPORT_VIEW"),
        (_, p) if p.starts_with("/analytics") => Some("REPORT_VIEW"),

        (_, p) if p.starts_with("/admin") => Some("BACKUP_RESTORE"),

        (_, p) if p.starts_with("/sync") => Some("SYNC_DEVICE"),

        (_, p) if p.starts_with("/audit") => Some("AUDIT_VIEW"),

        // /ws and anything unmapped: authentication only.
        _ => None,
    }
}

fn bypass_roles(role: &str) -> bool {
    role == "OWNER" || role == "ADMIN"
}

// ── Current-role cache (per user id), TTL 60 s ──────────────────────────────
// The JWT's role claim goes stale the moment a user is demoted — trusting it
// would let demoted admins keep owner-level bypass until the token expires.
// Authorization therefore always resolves the role from the database.

struct CachedRole {
    role: Option<String>,
    cached_at: std::time::Instant,
}

type RoleCache = Arc<RwLock<HashMap<String, CachedRole>>>;

static ROLE_CACHE: std::sync::OnceLock<RoleCache> = std::sync::OnceLock::new();

fn role_cache() -> &'static RoleCache {
    ROLE_CACHE.get_or_init(|| Arc::new(RwLock::new(HashMap::new())))
}

/// Resolve the user's *current* role name from the database (cached briefly).
/// `None` means the user no longer exists — callers must deny.
async fn current_db_role(
    state: &AppState,
    user_id: &str,
) -> Result<Option<String>, Response> {
    {
        let read = role_cache().read().await;
        if let Some(hit) = read.get(user_id) {
            if hit.cached_at.elapsed() < CACHE_TTL {
                return Ok(hit.role.clone());
            }
        }
    }

    let pool = state.pool.as_ref().ok_or_else(|| {
        (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(json!({"error": {"type": "service_unavailable", "message": "Database unavailable"}})),
        )
            .into_response()
    })?;

    let row: Option<Option<String>> = sqlx::query_scalar(
        r#"
        SELECT CASE
            WHEN r.id IS NOT NULL THEN upper(r.name)
            ELSE upper(u.role)
        END
        FROM users u
        LEFT JOIN roles r ON r.id = u.role_id
        WHERE u.id = $1::uuid
        "#,
    )
    .bind(user_id)
    .fetch_optional(pool)
    .await
    .map_err(|err| {
        tracing::error!("RBAC role lookup failed: {err:?}");
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({"error": {"type": "internal_error", "message": "Authorization lookup failed"}})),
        )
            .into_response()
    })?;

    let role = row.flatten();
    let mut write = role_cache().write().await;
    write.insert(
        user_id.to_string(),
        CachedRole { role: role.clone(), cached_at: std::time::Instant::now() },
    );
    Ok(role)
}

// ── Permission cache (per user id), TTL 60 s ────────────────────────────────

struct CachedPermissions {
    permissions: HashSet<String>,
    cached_at: std::time::Instant,
}

type PermissionCache = Arc<RwLock<HashMap<String, CachedPermissions>>>;

static CACHE: std::sync::OnceLock<PermissionCache> = std::sync::OnceLock::new();
const CACHE_TTL: std::time::Duration = std::time::Duration::from_secs(60);

fn cache() -> &'static PermissionCache {
    CACHE.get_or_init(|| Arc::new(RwLock::new(HashMap::new())))
}

async fn effective_permissions(
    state: &AppState,
    user_id: &str,
) -> Result<HashSet<String>, Response> {
    // Bypass is decided by the CURRENT database role — never the JWT claim.
    let role_name = match current_db_role(state, user_id).await? {
        Some(role) => role,
        None => {
            return Err((
                StatusCode::UNAUTHORIZED,
                Json(json!({"error": {"type": "unauthorized", "message": "User no longer exists"}})),
            )
                .into_response())
        }
    };

    if bypass_roles(&role_name) {
        return Ok(HashSet::new()); // empty = unrestricted
    }

    {
        let read = cache().read().await;
        if let Some(hit) = read.get(user_id) {
            if hit.cached_at.elapsed() < CACHE_TTL {
                return Ok(hit.permissions.clone());
            }
        }
    }

    let pool = state.pool.as_ref().ok_or_else(|| {
        (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(json!({"error": {"type": "service_unavailable", "message": "Database unavailable"}})),
        )
            .into_response()
    })?;

    let rows = sqlx::query(
        r#"
        SELECT DISTINCT p.code
        FROM users u
        LEFT JOIN roles r ON r.id = u.role_id OR upper(r.name) = upper(u.role)
        JOIN role_permissions rp ON rp.role_id = r.id
        JOIN permissions p ON p.id = rp.permission_id
        WHERE u.id = $1::uuid

        UNION

        SELECT DISTINCT p.code
        FROM user_permissions up
        JOIN permissions p ON p.id = up.permission_id
        WHERE up.user_id = $1::uuid AND up.granted = TRUE
        "#,
    )
    .bind(user_id)
    .fetch_all(pool)
    .await;

    let rows = match rows {
        Ok(r) => r,
        Err(err) => {
            tracing::error!("RBAC permission lookup failed: {err:?}");
            return Err((
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({"error": {"type": "internal_error", "message": "Authorization lookup failed"}})),
            )
                .into_response());
        }
    };

    let denied: HashSet<String> = sqlx::query(
        r#"
        SELECT p.code
        FROM user_permissions up
        JOIN permissions p ON p.id = up.permission_id
        WHERE up.user_id = $1::uuid AND up.granted = FALSE
        "#,
    )
    .bind(user_id)
    .fetch_all(pool)
    .await
    .unwrap_or_default()
    .into_iter()
    .filter_map(|r| r.try_get::<_, _>(0).ok())
    .collect();

    let mut permissions: HashSet<String> = rows
        .into_iter()
        .filter_map(|r| r.try_get::<String, _>(0).ok())
        .collect();

    for code in &denied {
        permissions.remove(code);
    }

    let mut write = cache().write().await;
    write.insert(
        user_id.to_string(),
        CachedPermissions {
            permissions: permissions.clone(),
            cached_at: std::time::Instant::now(),
        },
    );

    Ok(permissions)
}

// ── The middleware itself ───────────────────────────────────────────────────

pub async fn rbac_guard(
    State(state): State<Arc<AppState>>,
    req: Request,
    next: Next,
) -> Response {
    let method = req.method().clone();
    let path = req.uri().path().to_string();

    // Always let CORS preflight through.
    if method == Method::OPTIONS || PUBLIC_PATHS.iter().any(|p| path == *p) {
        return next.run(req).await;
    }

    // 1. Authenticate — every non-public route needs a valid Bearer token.
    let token: Option<String> = req
        .headers()
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .map(|s| s.to_string());

    let claims: Claims = match token {
        Some(t) => match decode::<Claims>(
            &t,
            &DecodingKey::from_secret(state.config.jwt_secret.as_bytes()),
            &Validation::default(),
        ) {
            Ok(data) => data.claims,
            Err(err) => {
                return (
                    StatusCode::UNAUTHORIZED,
                    Json(json!({"error": {"type": "unauthorized", "message": format!("Invalid token: {err}")}})),
                )
                    .into_response()
            }
        },
        None => {
            return (
                StatusCode::UNAUTHORIZED,
                Json(json!({"error": {"type": "unauthorized", "message": "Missing Authorization header"}})),
            )
                .into_response()
        }
    };

    // 2. Authorize — check the route's permission against the user's set.
    if let Some(permission) = required_permission(&method, &path) {
        let granted = match effective_permissions(&state, &claims.sub).await {
            Ok(set) => set.is_empty() /* bypass role */ || set.contains(permission),
            Err(resp) => return resp,
        };

        if !granted {
            tracing::warn!(
                "DENIED user={} role={} {} {} (missing {permission})",
                claims.sub, claims.role, method, path
            );
            return AppError::Forbidden(format!("Missing permission: {permission}")).into_response();
        }
    }

    next.run(req).await
}

/// Invalidate the cached permission set + role for one user (call after RBAC changes).
pub async fn invalidate_user(user_id: &str) {
    cache().write().await.remove(user_id);
    role_cache().write().await.remove(user_id);
}
