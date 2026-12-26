use std::sync::Arc;
use std::time::Duration;

use sqlx::postgres::PgPoolOptions;
use sqlx::PgPool;
use uuid::Uuid;

use rust_api::auth::models::Claims;
use rust_api::config::{AppConfig, AppState};
use rust_api::middleware::auth_guard::AuthUser;

/// Connect to `smart_billing_test` and bring its schema up to date.
///
/// Without a database the tests skip, so `cargo test` works on a fresh
/// checkout — except on CI, where a silent skip would be a false pass.
pub async fn test_state() -> Option<Arc<AppState>> {
    let url = std::env::var("SMART_TEST_DATABASE_URL").unwrap_or_else(|_| {
        "postgres://smart_billing:smart_billing@127.0.0.1:5432/smart_billing_test".to_string()
    });
    let pool = match PgPoolOptions::new()
        .max_connections(8)
        .acquire_timeout(Duration::from_secs(10))
        .connect(&url)
        .await
    {
        Ok(pool) => pool,
        Err(err) if std::env::var("CI").is_ok() => panic!("Test database unreachable: {err}"),
        Err(_) => return None,
    };
    rust_api::database::migrate::run(&pool).await.expect("migrate test database");

    let (events, _) = tokio::sync::broadcast::channel::<String>(1024);
    let mut config = AppConfig::from_env();
    config.jwt_secret = "test-secret".to_string();
    Some(Arc::new(AppState { config, pool: Some(pool), events }))
}

#[allow(dead_code)]
pub fn auth_for(user_id: Uuid, role: &str) -> AuthUser {
    AuthUser {
        claims: Claims {
            sub: user_id.to_string(),
            role: role.to_string(),
            exp: 4_102_444_799,
            jti: "test".to_string(),
            typ: "access".to_string(),
        },
    }
}

fn tag() -> String {
    let s = Uuid::new_v4().simple().to_string();
    s[..12].to_uppercase()
}

pub async fn make_store(pool: &PgPool) -> Uuid {
    let code = format!("STORE-{}", tag());
    sqlx::query_scalar::<_, Uuid>(
        "INSERT INTO stores (code, name, is_active) VALUES ($1, $2, TRUE) RETURNING id",
    )
    .bind(&code)
    .bind(format!("Test Store {}", tag()))
    .fetch_one(pool)
    .await
    .expect("insert store")
}

#[allow(dead_code)]
pub async fn make_terminal(pool: &PgPool, store_id: Uuid) -> (Uuid, String) {
    let code = format!("TERM-{}", tag());
    let id = sqlx::query_scalar::<_, Uuid>(
        "INSERT INTO terminals (store_id, code, name, terminal_type, is_active) VALUES ($1, $2, $3, 'POS', TRUE) RETURNING id",
    )
    .bind(store_id)
    .bind(&code)
    .bind(format!("Terminal {}", tag()))
    .fetch_one(pool)
    .await
    .expect("insert terminal");
    (id, code)
}

pub async fn make_cashier(pool: &PgPool, store_id: Uuid) -> Uuid {
    sqlx::query_scalar::<_, Uuid>(
        "INSERT INTO users (username, password_hash, role, store_id, is_active) VALUES ($1, $2, 'CASHIER', $3, TRUE) RETURNING id",
    )
    .bind(format!("cashier_{}", tag()))
    .bind("$argon2id$v=19$m=65536,t=3,p=1$testhashplaceholder")
    .bind(store_id)
    .fetch_one(pool)
    .await
    .expect("insert cashier")
}

pub async fn make_product(pool: &PgPool, initial_stock: f64) -> (Uuid, String) {
    let sku = format!("SKU-{}", tag());
    let id = sqlx::query_scalar::<_, Uuid>(
        r#"
        INSERT INTO products (sku, name, mrp, cost_price, selling_price, purchase_price,
                              stock_quantity, gst_rate, min_stock_level, is_active, is_weighted, quantity_precision)
        VALUES ($1, $2, 100.0, 60.0, 100.0, 60.0, $3, 18.0, 0, TRUE, FALSE, 2)
        RETURNING id
        "#,
    )
    .bind(&sku)
    .bind(format!("Test Product {}", tag()))
    .bind(initial_stock)
    .fetch_one(pool)
    .await
    .expect("insert product");
    (id, sku)
}

#[allow(dead_code)]
pub async fn make_customer(pool: &PgPool) -> Uuid {
    sqlx::query_scalar::<_, Uuid>(
        "INSERT INTO customers (name, phone, is_active) VALUES ($1, $2, TRUE) RETURNING id",
    )
    .bind(format!("Customer {}", tag()))
    .bind(format!("999{}", Uuid::new_v4().simple().to_string()[..7].to_uppercase()))
    .fetch_one(pool)
    .await
    .expect("insert customer")
}

#[allow(dead_code)]
pub async fn make_supplier(pool: &PgPool) -> Uuid {
    sqlx::query_scalar::<_, Uuid>(
        "INSERT INTO suppliers (code, name, outstanding_amount, is_active) VALUES ($1, $2, 0, TRUE) RETURNING id",
    )
    .bind(format!("SUP-{}", tag()))
    .bind(format!("Supplier {}", tag()))
    .fetch_one(pool)
    .await
    .expect("insert supplier")
}

#[allow(dead_code)]
pub fn to_f64(b: bigdecimal::BigDecimal) -> f64 {
    b.to_string().parse().unwrap_or(0.0)
}