//! Database backup/restore administration via pg_dump / pg_restore.
//! Restricted to the BACKUP_RESTORE permission (OWNER/ADMIN by default).

use std::io::Read;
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
        .route("/admin/backups/{filename}/verify", post(verify_backup))
}

fn backups_dir() -> PathBuf {
    std::env::var("SMART_BACKUP_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("backups"))
}

/// Path of a PostgreSQL command-line tool: `PG_BIN_PATH` if set, the default
/// Windows install otherwise, and plain `PATH` lookup on other systems.
fn pg_bin(name: &str) -> PathBuf {
    let exe = if cfg!(windows) { format!("{name}.exe") } else { name.to_string() };
    match std::env::var("PG_BIN_PATH") {
        Ok(dir) => PathBuf::from(dir).join(exe),
        Err(_) if cfg!(windows) => PathBuf::from(r"C:\Program Files\PostgreSQL\18\bin").join(exe),
        Err(_) => PathBuf::from(exe),
    }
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
    let pool = require_pool(&state.pool)?;
    let target = parse_target(&state.config.database_url)?;

    let dir = backups_dir();
    std::fs::create_dir_all(&dir)
        .map_err(|e| AppError::Internal(format!("Cannot create backup directory: {e}")))?;

    let stamp = chrono::Utc::now().format("%Y%m%d_%H%M%S");
    let filename = format!("smart_billing_{stamp}.dump");
    let out_path = dir.join(&filename);

    let status = tokio::process::Command::new(pg_bin("pg_dump"))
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

    crate::common::audit::write_audit(
        pool,
        Uuid::parse_str(&auth.claims.sub).ok(),
        "BACKUP_CREATED",
        "backup",
        None,
        None,
        serde_json::json!({ "filename": &filename, "size_bytes": size_bytes }),
    )
    .await;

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
    let pool = require_pool(&state.pool)?;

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

    let status = tokio::process::Command::new(pg_bin("pg_restore"))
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

    crate::common::audit::write_audit(
        pool,
        Uuid::parse_str(&auth.claims.sub).ok(),
        "BACKUP_RESTORED",
        "backup",
        None,
        None,
        serde_json::json!({ "filename": &filename, "size_bytes": 0 }),
    )
    .await;

    Ok(crate::common::response::ok_message(
        "Database restored from backup",
    ))
}

/// Validate a backup archive: SHA-256 integrity plus a structural read of the
/// pg_dump Table of Contents (via `pg_restore --list`). Recorded in
/// `backup_verifications` and audited.
pub async fn verify_backup(
    State(state): State<Arc<AppState>>,
    auth: AuthUser,
    Path(filename): Path<String>,
) -> Result<Json<ApiResponse<serde_json::Value>>, AppError> {
    let pool = require_pool(&state.pool)?;

    if !filename.ends_with(".dump") || filename.contains("..") || filename.contains('/') || filename.contains('\\') {
        return Err(crate::common::errors::AppError::BadRequest(
            "Invalid backup filename".into(),
        ));
    }

    let path = backups_dir().join(&filename);
    if !path.exists() {
        return Err(crate::common::errors::AppError::NotFound("Backup not found".to_string()));
    }

    let size_bytes = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
    let sha256 = tokio::task::spawn_blocking({
        let path = path.clone();
        move || sha256_hex(&path)
    })
    .await
    .map_err(|e| AppError::Internal(format!("Backup hashing task failed: {e}")))?
    .map_err(|e| AppError::Internal(format!("Backup hash failed: {e}")))?;

    let toc = tokio::process::Command::new(pg_bin("pg_restore"))
        .arg("--list")
        .arg(&path)
        .output()
        .await
        .map_err(|e| AppError::Internal(format!("Failed to launch pg_restore: {e}")))?;

    let archive_ok = toc.status.success();
    let toc_note = String::from_utf8_lossy(&toc.stdout).trim().to_string();
    let status_str = if archive_ok { "VERIFIED" } else { "FAILED" };

    sqlx::query(
        r#"
        INSERT INTO backup_verifications
            (backup_filename, backup_size_bytes, sha256, status, detail, verified_by, verified_at)
        VALUES ($1, $2, $3, $4, $5, $6, now())
        "#,
    )
    .bind(&filename)
    .bind(size_bytes as i64)
    .bind(&sha256)
    .bind(status_str)
    .bind(serde_json::json!({
        "archive_ok": archive_ok,
        "toc_lines": toc_note.lines().count(),
        "stderr": String::from_utf8_lossy(&toc.stderr).trim(),
    }))
    .bind(Uuid::parse_str(&auth.claims.sub).ok())
    .execute(pool)
    .await?;

    crate::common::audit::write_audit(
        pool,
        Uuid::parse_str(&auth.claims.sub).ok(),
        "BACKUP_VERIFIED",
        "backup",
        None,
        None,
        serde_json::json!({ "filename": &filename, "size_bytes": size_bytes }),
    )
    .await;

    if !archive_ok {
        return Err(crate::common::errors::AppError::Internal(
            "Backup archive could not be read by pg_restore".to_string(),
        ));
    }

    Ok(ApiResponse::ok_with_message(
        serde_json::json!({
            "filename": filename,
            "size_bytes": size_bytes,
            "sha256": sha256,
            "status": status_str,
        }),
        "Backup verified",
    ))
}

fn sha256_hex(path: &std::path::Path) -> Result<String, std::io::Error> {
    use sha2::Digest;
    let mut file = std::fs::File::open(path)?;
    let mut hasher = sha2::Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hex::encode(hasher.finalize()))
}
