use sqlx::PgPool;
use uuid::Uuid;

pub async fn write_audit(
    pool: &PgPool,
    user_id: Option<Uuid>,
    action: &str,
    entity_type: &str,
    entity_id: Option<Uuid>,
    old_value: Option<serde_json::Value>,
    new_value: serde_json::Value,
) {
    let username: Option<String> = match user_id {
        Some(uid) => sqlx::query_scalar("SELECT username FROM users WHERE id = $1")
            .bind(uid)
            .fetch_optional(pool)
            .await
            .ok()
            .flatten(),
        None => None,
    };

    let _ = sqlx::query(
        r#"
        INSERT INTO audit_logs (user_id, username, action, entity_type, entity_id, old_value, new_value)
        VALUES ($1, $2, $3, $4, $5, $6, $7)
        "#,
    )
    .bind(user_id)
    .bind(username)
    .bind(action)
    .bind(entity_type)
    .bind(entity_id)
    .bind(old_value)
    .bind(new_value)
    .execute(pool)
    .await;
}