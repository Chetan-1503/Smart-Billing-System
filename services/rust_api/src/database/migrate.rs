//! Applies pending schema migrations at start-up.

use sqlx::{Executor, PgPool};

macro_rules! migrations {
    ($($name:literal),* $(,)?) => {
        &[$(($name, include_str!(concat!("../../schema/", $name, ".sql")))),*]
    };
}

const MIGRATIONS: &[(&str, &str)] = migrations![
    "001_initial",
    "002_extended_schema",
    "003_full_schema",
    "004_payments_ledgers",
    "005_seed_admin",
    "006_id_defaults_and_system_user",
    "007_numeric_to_double",
    "008_rbac_enforcement",
    "009_expenses_align",
    "010_stock_counts",
    "011_analytics_mart",
    "012_backup_permission",
    "013_purchase_returns",
    "014_hardening",
    "015_integrity",
];

/// Databases built by hand before the migrator existed already contain 001–014.
const LAST_MANUAL: usize = 14;

pub async fn run(pool: &PgPool) -> Result<(), sqlx::Error> {
    let mut conn = pool.acquire().await?;
    // Two API instances starting together must not migrate at the same time.
    sqlx::query("SELECT pg_advisory_lock(7310015)").execute(&mut *conn).await?;
    let result = apply(&mut conn).await;
    let _ = sqlx::query("SELECT pg_advisory_unlock(7310015)").execute(&mut *conn).await;
    result
}

async fn apply(conn: &mut sqlx::PgConnection) -> Result<(), sqlx::Error> {
    conn.execute(
        "CREATE TABLE IF NOT EXISTS schema_migrations (
             name TEXT PRIMARY KEY, applied_at TIMESTAMPTZ NOT NULL DEFAULT now())",
    )
    .await?;

    let mut done: Vec<String> = sqlx::query_scalar("SELECT name FROM schema_migrations")
        .fetch_all(&mut *conn)
        .await?;

    let built_by_hand: bool = sqlx::query_scalar(
        "SELECT to_regclass('public.backup_verifications') IS NOT NULL",
    )
    .fetch_one(&mut *conn)
    .await?;
    if done.is_empty() && built_by_hand {
        for (name, _) in &MIGRATIONS[..LAST_MANUAL] {
            record(conn, name).await?;
            done.push(name.to_string());
        }
        tracing::info!("Existing database detected — baselined at {}", MIGRATIONS[LAST_MANUAL - 1].0);
    }

    for (name, sql) in MIGRATIONS {
        if done.iter().any(|d| d == name) {
            continue;
        }
        // 008 manages its own transaction, so scripts run as plain batches.
        // A multi-statement batch is atomic in PostgreSQL either way.
        conn.execute(*sql).await?;
        record(conn, name).await?;
        tracing::info!("Applied migration {name}");
    }
    Ok(())
}

async fn record(conn: &mut sqlx::PgConnection, name: &str) -> Result<(), sqlx::Error> {
    sqlx::query("INSERT INTO schema_migrations (name) VALUES ($1) ON CONFLICT DO NOTHING")
        .bind(name)
        .execute(conn)
        .await
        .map(|_| ())
}
