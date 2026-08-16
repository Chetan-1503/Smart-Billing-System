use sqlx::postgres::PgPoolOptions;
use sqlx::PgPool;
use std::time::Duration;

/// Create a PostgreSQL connection pool.
/// Returns `None` if the connection fails (allows offline stub mode).
pub async fn create_pool(database_url: &str) -> Option<PgPool> {
    tracing::info!("Connecting to PostgreSQL pool at {}", database_url);

    match PgPoolOptions::new()
        .max_connections(10)
        .acquire_timeout(Duration::from_secs(3))
        .connect(database_url)
        .await
    {
        Ok(pool) => {
            tracing::info!("Successfully connected to PostgreSQL!");
            Some(pool)
        }
        Err(err) => {
            tracing::warn!(
                "Failed to connect to PostgreSQL: {}. Running API server in offline stub mode.",
                err
            );
            None
        }
    }
}
