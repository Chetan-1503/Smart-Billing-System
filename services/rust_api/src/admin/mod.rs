//! Database backup/restore administration via pg_dump / pg_restore.
//! Restricted to the BACKUP_RESTORE permission (OWNER/ADMIN by default).

use std::path::PathBuf;
use std::sync::Arc;

use axum::{
    extract::{Path, State},
    routing::{get, post},
    Json, Router,
};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::common::errors::{require_pool, AppError};
use crate::common::response::ApiResponse;
use crate::config::AppState;
use crate::middleware::auth_guard::AuthUser;

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/admin/backups", get(list_backups).post(create_backup))
        .route("/admin/backups/{filename}/restore", post(restore_backup))
}

fn backups_dir() -> PathBuf {
    std::env::var("SMART_BACKUP_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("backups"))
}

fn pg_bin(name: &str) -> PathBuf {
    let exe = std::env::var("PG_BIN_PATH")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from(r"C:\Program Files\PostgreSQL\18\bin"));
    exe.join(name)
}

#[derive(Debug, Serialize)]
pub struct BackupFile {
    pub filename: String,
    pub size_bytes: u64,
    pub created_at: String,
}

/// Parse "postgres://user:pass@host:port/db?params" into components for pg tools.
struct DbTarget {
    host: String,
    port: String,
    user: String,
    password: String,
    db_name: String,
}

fn parse_target(database_url: &str) -> Result<DbTarget, AppError> {
    let rest = database_url
        .strip_prefix("postgres://")
        .or_else(|| database_url.strip_prefix("postgresql://"))
        .ok_or_else(|| AppError::Internal("Unsupported DATABASE_URL scheme".into()))?;

    let without_params = rest.split('?').next().unwrap_or(rest);
    let (auth, hostpart_db) = without_params
        .split_once('@')
        .ok_or_else(|| AppError::Internal("DATABASE_URL missing credentials".into()))?;
    let (user, password) = auth.split_once(':').ok_or_else(|| {
        AppError::Internal("DATABASE_URL missing password".into())
    })?;
    let mut parts = hostpart_db.splitn(2, '/');
    let (host, port) = parts.next().unwrap_or("127.0.0.1").split_once(':').unwrap_or((parts.next().unwrap_or("127.0.0.1"), "5432"));
    let db_name = parts.next().unwrap_or("smart_billing");

    Ok(DbTarget {
        host: host.to_string(),
        port: port.to_string(),
        user: user.to_string(),
        password: password.to_string(),
        db_name: db_name.to_string(),
    })
}

pub async fn list_backups(
    State(state): State<Arc<AppState>>,
) -> Result<Json<ApiResponse<Vec<BackupFile>>>, AppError> {
    require_pool(&state.pool)?;

    let dir = backups_dir();
    if !dir.exists() {
        return Ok(ApiResponse::list(vec![]));
    }

    let mut files: Vec<BackupFile> = Vec::new();
    if let Ok(entries) = std::fs::read_dir(&dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) == Some("dump") {
                let meta = entry.metadata().ok();
                files.push(BackupFile {
                    filename: path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
                    size_bytes: meta.as_ref().map(|m| m.len()).unwrap_or(0),
                    created_at: meta
                        .and_then(|m| m.modified().ok())
                        .map(|t| chrono::DateTime::<chrono::Utc>::from(t).format("%Y-%m-%d %H:%M:%S").to_string())
                        .unwrap_or_default(),
                });
            }
        }
    }
    files.sort_by(|a, b| b.created_at.cmp(&a.created_at));

    Ok(ApiResponse::list(files))
}

#[derive(Debug, Serialize)]
pub struct BackupResult {
    pub filename: String,
    pub size_bytes: u64,
}

pub async fn create_backup(
    State(state): State<Arc<AppState>>,
    auth: AuthUser,
) -> Result<Json<ApiResponse<BackupResult>>, AppError> {
    require_pool(&state.pool)?;
    let target = parse_target(&state.config.database_url)?;

    let dir = backups_dir();
    std::fs::create_dir_all(&dir)
        .map_err(|e| AppError::Internal(format!("Cannot create backup directory: {e}")))?;

    let stamp = chrono::Utc::now().format("%Y%m%d_%H%M%S");
    let filename = format!("smart_billing_{stamp}.dump");
    let out_path = dir.join(&filename);

    let status = tokio::process::Command::new(pg_bin("pg_dump.exe"))
        .arg("--format=custom")
        .arg("--no-owner")
        .arg(format!("--host={}", target.host))
        .arg(format!("--port={}", target.port))
        .arg(format!("--username={}", target.user))
        .arg(format!("--file={}", out_path.display()))
        .arg(&target.db_name)
        .env("PGPASSWORD", &target.password)
        .output()
        .await
        .map_err(|e| AppError::Internal(format!("Failed to launch pg_dump: {e}")))?;

    if !status.status.success() {
        let _ = std::fs::remove_file(&out_path);
        let stderr = String::from_utf8_lossy(&status.stderr);
        return Err(AppError::Internal(format!("pg_dump failed: {}", stderr.trim())));
    }

    let size_bytes = std::fs::metadata(&out_path).map(|m| m.len()).unwrap_or(0);

    write_audit(&state, &auth, "BACKUP_CREATED", &filename, size_bytes).await;

    Ok(ApiResponse::ok_with_message(
        BackupResult { filename, size_bytes },
        "Backup created",
    ))
}

#[derive(Debug, Deserialize)]
pub struct RestoreRequest {
    /// Must be typed exactly to confirm a destructive operation.
    pub confirm_filename: String,
}

pub async fn restore_backup(
    State(state): State<Arc<AppState>>,
    auth: AuthUser,
    Path(filename): Path<String>,
    Json(req): Json<RestoreRequest>,
) -> Result<Json<serde_json::Value>, AppError> {
    require_pool(&state.pool)?;

    // Hard safety checks before anything destructive happens.
    if req.confirm_filename != filename {
        return Err(crate::common::errors::AppError::BadRequest(
            "Confirmation filename does not match the requested backup".into(),
        ));
    }
    if !filename.ends_with(".dump") || filename.contains("..") || filename.contains('/') || filename.contains('\\') {
        return Err(crate::common::errors::AppError::BadRequest(
            "Invalid backup filename".into(),
        ));
    }

    let path = backups_dir().join(&filename);
    if !path.exists() {
        return Err(crate::common::errors::AppError::NotFound("Backup not found".to_string()));
    }

    let target = parse_target(&state.config.database_url)?;

    let status = tokio::process::Command::new(pg_bin("pg_restore.exe"))
        .arg("--clean")
        .arg("--if-exists")
        .arg("--no-owner")
        .arg(format!("--host={}", target.host))
        .arg(format!("--port={}", target.port))
        .arg(format!("--username={}", target.user))
        .arg("--dbname")
        .arg(&target.db_name)
        .arg(&path)
        .env("PGPASSWORD", &target.password)
        .output()
        .await
        .map_err(|e| AppError::Internal(format!("Failed to launch pg_restore: {e}")))?;

    if !status.status.success() {
        let stderr = String::from_utf8_lossy(&status.stderr);
        return Err(AppError::Internal(format!("pg_restore failed: {}", stderr.trim())));
    }

    write_audit(&state, &auth, "BACKUP_RESTORED", &filename, 0).await;

    Ok(crate::common::response::ok_message(
        "Database restored from backup",
    ))
}

async fn write_audit(state: &AppState, auth: &AuthUser, action: &str, detail: &str, size: u64) {
    if let Some(pool) = &state.pool {
        let user_id = Uuid::parse_str(&auth.claims.sub).ok();
        let username: Option<String> = match (&pool, user_id) {
            (_, Some(uid)) => sqlx::query_scalar("SELECT username FROM users WHERE id = $1")
                .bind(uid)
                .fetch_optional(pool)
                .await
                .ok()
                .flatten(),
            _ => None,
        };
        let _ = sqlx::query(
            "INSERT INTO audit_logs (user_id, username, action, entity_type, entity_id, new_value) \
             VALUES ($1, $2, $3, 'backup', NULL, $4)",
        )
        .bind(user_id)
        .bind(username)
        .bind(action)
        .bind(serde_json::json!({ "filename": detail, "size_bytes": size }))
        .execute(pool)
        .await;
    }
}
