mod common;

use axum::extract::{Path, State};
use axum::Json;
use serde_json::json;
use uuid::Uuid;

use rust_api::billing::{create_sale, CreateSaleItem, CreateSaleRequest};
use rust_api::registers::{
    close_register, open_register, reconcile_register, CloseRegisterRequest,
    OpenRegisterRequest, ReconcileRegisterRequest,
};

#[tokio::test]
async fn full_register_shift_reconciles_exactly() {
    let Some(state) = common::test_state().await else {
        eprintln!("SKIP: connect to smart_billing_test to run (scripts/init_test_db.ps1)");
        return;
    };
    let pool = state.pool.clone().unwrap();

    let store = common::make_store(&pool).await;
    let (_terminal, terminal_code) = common::make_terminal(&pool, store).await;
    let cashier = common::make_cashier(&pool, store).await;
    let (_product_id, sku) = common::make_product(&pool, 50.0).await;
    let auth = common::auth_for(cashier, "CASHIER");

    let open = open_register(
        State(state.clone()),
        auth.clone(),
        Json(OpenRegisterRequest {
            opening_cash: Some(200.0),
            terminal_code: Some(terminal_code.clone()),
            store_id: Some(store),
            notes: None,
        }),
    )
    .await
    .expect("open register should succeed")
    .0
    .data;

    assert_eq!(open.status, "OPEN");
    assert_eq!(open.cashier_id, Some(cashier));

    // A 3 x 100 = 300 cash sale inside the open shift.
    let sale = create_sale(
        State(state.clone()),
        Json(CreateSaleRequest {
            bill_no: format!("BILL-{}", Uuid::new_v4().simple()),
            counter_id: "C1".to_string(),
            cashier_id: cashier,
            customer_name: None,
            customer_phone: None,
            customer_id: None,
            discount_amount: None,
            payment_method: Some("CASH".to_string()),
            payment_split: Some(json!({ "cash": 300.0 })),
            register_session_id: Some(open.id),
            terminal_code: Some(terminal_code.clone()),
            items: vec![CreateSaleItem {
                sku: sku.clone(),
                product_name: "Test Item".to_string(),
                quantity: 3.0,
                unit_price: 100.0,
                gst_rate: Some(18.0),
                discount_amount: None,
            }],
        }),
    )
    .await
    .expect("create sale in open shift should succeed");

    let _ = sale;

    // Closing: expected = 200 opening + 300 cash sales = 500, no variance.
    let closed = close_register(
        State(state.clone()),
        auth.clone(),
        Path(open.id),
        Json(CloseRegisterRequest {
            actual_cash: 500.0,
            notes: None,
        }),
    )
    .await
    .expect("close register should succeed")
    .0
    .data;

    assert_eq!(closed.status, "CLOSED");
    let expected = common::to_f64(closed.expected_cash.clone().unwrap());
    let variance = common::to_f64(closed.variance.clone().unwrap());
    assert!(
        (expected - 500.0).abs() < 0.01,
        "expected cash should equal opening + cash sales, got {expected}"
    );
    assert!(variance.abs() < 0.01, "variance should be zero, got {variance}");

    // Reconciling again must be rejected (already CLOSED, not OPEN).
    let reopened = close_register(
        State(state.clone()),
        auth.clone(),
        Path(open.id),
        Json(CloseRegisterRequest {
            actual_cash: 500.0,
            notes: None,
        }),
    )
    .await
    .is_err();
    assert!(reopened, "closing a non-OPEN register must fail");

    // Reconcile marks the shift verified.
    let reconciled = reconcile_register(
        State(state.clone()),
        auth.clone(),
        Path(open.id),
        Json(ReconcileRegisterRequest { notes: None }),
    )
    .await
    .expect("reconcile register should succeed")
    .0
    .data;
    assert_eq!(reconciled.status, "RECONCILED");

    // Every step must be auditable.
    let audits: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM audit_logs WHERE entity_type = 'register' AND entity_id = $1",
    )
    .bind(open.id)
    .fetch_one(&pool)
    .await
    .expect("count audits");
    assert!(audits >= 3, "expected opened+closed+reconciled audits, got {audits}");
}