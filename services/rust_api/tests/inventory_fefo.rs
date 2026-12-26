mod common;

use axum::extract::{Path, State};
use axum::Json;
use chrono::NaiveDate;
use sqlx::PgPool;
use uuid::Uuid;

use rust_api::billing::{cancel_sale, create_sale, CreateSaleItem, CreateSaleRequest};

async fn seed_batch(
    pool: &PgPool,
    product_id: Uuid,
    batch_no: &str,
    qty: f64,
    expiry: Option<NaiveDate>,
) -> Uuid {
    sqlx::query_scalar::<_, Uuid>(
        "INSERT INTO inventory_batches (product_id, batch_no, quantity_on_hand, mrp, cost_price, expiry_date) VALUES ($1, $2, $3, 100.0, 60.0, $4) RETURNING id",
    )
    .bind(product_id)
    .bind(batch_no)
    .bind(qty)
    .bind(expiry)
    .fetch_one(pool)
    .await
    .expect("insert batch")
}

async fn batch_qty(pool: &PgPool, batch_id: Uuid) -> f64 {
    sqlx::query_scalar::<_, f64>("SELECT quantity_on_hand FROM inventory_batches WHERE id = $1")
        .bind(batch_id)
        .fetch_one(pool)
        .await
        .expect("batch qty")
}

async fn stock(pool: &PgPool, product_id: Uuid) -> f64 {
    sqlx::query_scalar::<_, f64>("SELECT stock_quantity FROM products WHERE id = $1")
        .bind(product_id)
        .fetch_one(pool)
        .await
        .expect("stock")
}

#[tokio::test]
async fn fefo_consumes_earliest_expiry_first() {
    let Some(state) = common::test_state().await else {
        eprintln!("SKIP: connect to smart_billing_test to run (scripts/init_test_db.ps1)");
        return;
    };
    let pool = state.pool.clone().unwrap();

    let store = common::make_store(&pool).await;
    let _ = store;

    let (product_id, _sku) = common::make_product(&pool, 0.0).await;

    let early = seed_batch(&pool, product_id, "EARLY", 10.0, Some(NaiveDate::from_ymd_opt(2099, 1, 1).unwrap())).await;
    let soon = seed_batch(&pool, product_id, "SOON", 20.0, Some(NaiveDate::from_ymd_opt(2098, 6, 1).unwrap())).await;
    let never = seed_batch(&pool, product_id, "NEVER", 40.0, None).await;

    // Product stock matches the three lanes.
    sqlx::query("UPDATE products SET stock_quantity = 70.0 WHERE id = $1")
        .bind(product_id)
        .execute(&pool)
        .await
        .expect("set stock");

    let mut tx = pool.begin().await.expect("begin");
    let (_moves, new_stock) =
        rust_api::inventory::fefo::deduct_fefo(&mut tx, product_id, 25.0, "SALE", "SALE", Uuid::new_v4(), None)
            .await
            .expect("FEFO deduction");
    tx.commit().await.expect("commit");

    assert!((new_stock - 45.0).abs() < 1e-6, "new stock should be 45, got {new_stock}");

    // Soonest expiry (2098) is partially consumed, mid expiry (2099) fully, NULL never batch untouched.
    assert!((batch_qty(&pool, soon).await - 0.0).abs() < 1e-6, "SOON batch should be consumed first");
    assert!((batch_qty(&pool, early).await - 5.0).abs() < 1e-6, "EARLY batch should be partially consumed");
    assert!((batch_qty(&pool, never).await - 40.0).abs() < 1e-6, "NULL-expiry batch must never be touched first");

    // Every lane move was recorded with its batch id.
    let rows: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM inventory_transactions WHERE product_id = $1 AND transaction_type = 'SALE' AND batch_id IS NOT NULL",
    )
    .bind(product_id)
    .fetch_one(&pool)
    .await
    .expect("count lanes");
    assert_eq!(rows, 2, "expected two per-batch ledger rows");
}

#[tokio::test]
async fn cancel_sale_restores_exact_batch_lanes() {
    let Some(state) = common::test_state().await else {
        eprintln!("SKIP: connect to smart_billing_test to run (scripts/init_test_db.ps1)");
        return;
    };
    let pool = state.pool.clone().unwrap();

    let store = common::make_store(&pool).await;
    let cashier = common::make_cashier(&pool, store).await;
    let (product_id, sku) = common::make_product(&pool, 0.0).await;
    let lane = seed_batch(&pool, product_id, "LANE-1", 20.0, None).await;
    sqlx::query("UPDATE products SET stock_quantity = 20.0 WHERE id = $1")
        .bind(product_id)
        .execute(&pool)
        .await
        .expect("set stock");

    let sale = create_sale(
        State(state.clone()),
        common::auth_for(cashier, "CASHIER"),
        Json(CreateSaleRequest {
            bill_no: format!("BILL-{}", Uuid::new_v4().simple()),
            counter_id: "C1".to_string(),
            customer_name: None,
            customer_phone: None,
            customer_id: None,
            discount_amount: None,
            payment_method: Some("CASH".to_string()),
            payment_split: None,
            register_session_id: None,
            terminal_code: None,
            items: vec![CreateSaleItem {
                sku: sku.clone(),
                product_name: "Item".to_string(),
                quantity: 5.0,
                unit_price: 100.0,
                discount_amount: None,
            }],
        }),
    )
    .await
    .expect("sale")
    .0
    .data;

    assert!((stock(&pool, product_id).await - 15.0).abs() < 1e-6);
    assert!((batch_qty(&pool, lane).await - 15.0).abs() < 1e-6);

    let sale_id = sale.sale.id;
    let _ = cancel_sale(State(state.clone()), common::auth_for(cashier, "MANAGER"), Path(sale_id))
        .await
        .expect("cancel sale");

    assert!(
        (stock(&pool, product_id).await - 20.0).abs() < 1e-6,
        "stock should be restored to 20"
    );
    assert!(
        (batch_qty(&pool, lane).await - 20.0).abs() < 1e-6,
        "the exact batch lane must be topped back up"
    );
}