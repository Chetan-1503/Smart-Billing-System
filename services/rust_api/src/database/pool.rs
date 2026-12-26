use sqlx::postgres::PgPoolOptions;
use sqlx::PgPool;
use std::time::Duration;

/// Create a PostgreSQL connection pool. Returns `None` when the database is
/// unreachable, so the API can still start and answer 503.
///
/// Every connection runs in the store's time zone: "today" and monthly reports
/// must follow the shop's clock, not the server's.
pub async fn create_pool(database_url: &str, time_zone: &str) -> Option<PgPool> {
    let time_zone = time_zone.to_owned();
    let result = PgPoolOptions::new()
        .max_connections(10)
        .acquire_timeout(Duration::from_secs(3))
        .after_connect(move |conn, _| {
            let time_zone = time_zone.clone();
            Box::pin(async move {
                sqlx::query("SELECT set_config('TimeZone', $1, false)")
                    .bind(time_zone)
                    .execute(conn)
                    .await?;
                Ok(())
            })
        })
        .connect(database_url)
        .await;

    match result {
        Ok(pool) => Some(pool),
        Err(err) => {
            tracing::error!("Cannot connect to PostgreSQL: {err}. Requests will return 503.");
            None
        }
    }
}
