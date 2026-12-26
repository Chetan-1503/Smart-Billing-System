mod common;

use std::sync::Arc;

use axum::extract::{Json, Path, State};
use serde_json::json;

use rust_api::billing::{create_sale, CreateSaleItem, CreateSaleRequest};
use rust_api::config::AppState;
use rust_api::purchases::{create_purchase, CreatePurchaseItem, CreatePurchaseRequest};
use rust_api::suppliers::{
    record_supplier_payment, RecordSupplierPaymentRequest,
};
use rust_api::sync::engine::process_sync_envelope;
use rust_api::sync::{SyncEvent, SyncIngestResult};

fn state_of(state: &Arc<AppState>) -> State<Arc<AppState>> {
    State(state.clone())
}

#[tokio::test]
async fn supplier_ledger_and_payment_status() {
    let Some(state) = common::test_state().await else {
        eprintln!("SKIP: connect to smart_billing_test to run (scripts/init_test_db.ps1)");
        return;
    };
    let pool = state.pool.clone().unwrap();

    let store = common::make_store(&pool).await;
    let cashier = common::make_cashier(&pool, store).await;
    let supplier = common::make_supplier(&pool).await;
    let (product_id, _sku) = common::make_product(&pool, 0.0).await;

    let purchase = create_purchase(
        state_of(&state),
        Json(CreatePurchaseRequest {
            purchase_no: format!("PO-{}", uuid::Uuid::new_v4().simple()),
            supplier_id: supplier,
            store_id: store,
            discount_amount: None,
            items: vec![CreatePurchaseItem {
                product_id,
                quantity_ordered: 10.0,
                unit_cost: 50.0,
                gst_rate: Some(18.0),
            }],
        }),
    )
    .await
    .expect("create purchase")
    .0
    .data;

    // PURCHASE posted with a running balance_after equal to the new outstanding.
    let (ledger_type, amount, balance_after): (String, bigdecimal::BigDecimal, bigdecimal::BigDecimal) = sqlx::query_as(
        "SELECT transaction_type, amount, balance_after FROM supplier_transactions WHERE reference_type = 'PURCHASE' AND reference_id = $1",
    )
    .bind(purchase.purchase.id)
    .fetch_one(&pool)
    .await
    .expect("supplier ledger row");
    assert_eq!(ledger_type, "PURCHASE");
    assert!((common::to_f64(amount.clone()) - 590.0).abs() < 0.01, "590 incl. GST, got {amount}");
    assert!((common::to_f64(balance_after) - 590.0).abs() < 0.01, "balance_after tracks supplier");

    // Pay off the full amount -> payment_status flips to PAID, ledger records a PAYMENT credit.
    let _ = record_supplier_payment(
        state_of(&state),
        common::auth_for(cashier, "MANAGER"),
        Path(supplier),
        Json(RecordSupplierPaymentRequest {
            amount: 590.0,
            payment_method: Some("CASH".to_string()),
            purchase_id: Some(purchase.purchase.id),
            reference: None,
        }),
    )
    .await
    .expect("supplier payment");

    let pay_tx: (String, bigdecimal::BigDecimal) = sqlx::query_as(
        "SELECT transaction_type, amount FROM supplier_transactions WHERE reference_type = 'SUPPLIER_PAYMENT' AND supplier_id = $1",
    )
    .bind(supplier)
    .fetch_one(&pool)
    .await
    .expect("payment ledger row");
    assert_eq!(pay_tx.0, "PAYMENT");
    assert!((common::to_f64(pay_tx.1) + 590.0).abs() < 0.01, "payment is a negative entry");

    let status: String = sqlx::query_scalar("SELECT payment_status FROM purchases WHERE id = $1")
        .bind(purchase.purchase.id)
        .fetch_one(&pool)
        .await
        .expect("payment status");
    assert_eq!(status, "PAID");

    let outstanding: f64 = sqlx::query_scalar("SELECT outstanding_amount FROM suppliers WHERE id = $1")
        .bind(supplier)
        .fetch_one(&pool)
        .await
        .expect("outstanding");
    assert!(outstanding.abs() < 0.01, "supplier settled, got {outstanding}");
}

#[tokio::test]
async fn credit_sale_posts_customer_ledger() {
    let Some(state) = common::test_state().await else {
        eprintln!("SKIP: connect to smart_billing_test to run (scripts/init_test_db.ps1)");
        return;
    };
    let pool = state.pool.clone().unwrap();

    let store = common::make_store(&pool).await;
    let cashier = common::make_cashier(&pool, store).await;
    let customer = common::make_customer(&pool).await;
    let (_product_id, sku) = common::make_product(&pool, 20.0).await;

    let _ = create_sale(
        state_of(&state),
        common::auth_for(cashier, "CASHIER"),
        Json(CreateSaleRequest {
            bill_no: format!("BILL-{}", uuid::Uuid::new_v4().simple()),
            counter_id: "C1".to_string(),
            customer_name: Some("Credit Customer".to_string()),
            customer_phone: None,
            customer_id: Some(customer),
            discount_amount: None,
            payment_method: Some("CREDIT".to_string()),
            payment_split: Some(json!({ "credit": 200.0 })),
            register_session_id: None,
            terminal_code: None,
            items: vec![CreateSaleItem {
                sku,
                product_name: "Item".to_string(),
                quantity: 2.0,
                unit_price: 100.0,
                discount_amount: None,
            }],
        }),
    )
    .await
    .expect("credit sale");

    let balance: bigdecimal::BigDecimal = sqlx::query_scalar("SELECT balance FROM customers WHERE id = $1")
        .bind(customer)
        .fetch_one(&pool)
        .await
        .expect("customer balance");
    assert!((common::to_f64(balance) - 200.0).abs() < 0.01, "receivable should be 200");

    let (tx_type, amount, balance_after): (String, f64, f64) = sqlx::query_as(
        "SELECT transaction_type, amount, balance_after FROM customer_transactions WHERE customer_id = $1",
    )
    .bind(customer)
    .fetch_one(&pool)
    .await
    .expect("customer ledger");
    assert_eq!(tx_type, "SALE");
    assert!((amount - 200.0).abs() < 0.01);
    assert!((balance_after - 200.0).abs() < 0.01, "running balance_after");
}

#[tokio::test]
async fn sync_pushes_are_idempotent_and_stock_adjustments_apply_deltas() {
    let Some(state) = common::test_state().await else {
        eprintln!("SKIP: connect to smart_billing_test to run (scripts/init_test_db.ps1)");
        return;
    };
    let pool = state.pool.clone().unwrap();

    let store = common::make_store(&pool).await;
    let (product_id, _sku) = common::make_product(&pool, 10.0).await;
    let cashier = common::make_cashier(&pool, store).await;
    let actor = rust_api::sync::engine::Actor { user_id: cashier, can_adjust_stock: true };

    let event_id = format!("EVT-{}", uuid::Uuid::new_v4().simple());
    let payload = json!({
        "event_id": event_id,
        "product_id": product_id.to_string(),
        "adjustment_qty": 5.0,
        "reason": "COUNT_DIFFERENCE",
    });

    let envelope = vec![SyncEvent {
        event_id: event_id.clone(),
        device_id: "POS-TEST".to_string(),
        event_type: "STOCK_ADJUSTED".to_string(),
        payload: payload.clone(),
        occurred_at: "2026-08-30T10:00:00Z".to_string(),
    }];

    let SyncIngestResult { processed, skipped_duplicates, .. } =
        process_sync_envelope(&state, envelope.clone(), actor).await.expect("push once");
    assert_eq!(processed, 1);
    assert_eq!(skipped_duplicates, 0);

    // Re-sending the identical event is skipped (idempotency).
    let SyncIngestResult { processed, skipped_duplicates, .. } =
        process_sync_envelope(&state, envelope, actor).await.expect("push twice");
    assert_eq!(processed, 0);
    assert_eq!(skipped_duplicates, 1);

    // Delta applied exactly once — never last-write-wins.
    let stock: f64 = sqlx::query_scalar("SELECT stock_quantity FROM products WHERE id = $1")
        .bind(product_id)
        .fetch_one(&pool)
        .await
        .expect("stock after sync");
    assert!((stock - 15.0).abs() < 1e-6, "10 + 5 delta once, got {stock}");

    let status: String = sqlx::query_scalar(
        "SELECT status FROM sync_events WHERE aggregate_id = $1 AND event_type = 'STOCK_ADJUSTED'",
    )
    .bind(&event_id)
    .fetch_one(&pool)
    .await
    .expect("event status");
    assert_eq!(status, "processed");

    // The adjusted move is visible in the ledger with its delta trace.
    let rows: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM inventory_transactions WHERE reference_type = 'STOCK_ADJUSTED' AND product_id = $1",
    )
    .bind(product_id)
    .fetch_one(&pool)
    .await
    .expect("count adjustments");
    assert_eq!(rows, 1, "exactly one delta ledger row, got {rows}");
}