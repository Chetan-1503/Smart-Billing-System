//! One test per way the shop's money, stock or access could go wrong.
//! Each of these failed before the integrity release.

mod common;

use std::sync::Arc;

use axum::extract::{Json, Path, Query, State};
use rust_api::auth::{self, models::*};
use rust_api::billing::*;
use rust_api::common::errors::AppError;
use rust_api::config::AppState;
use rust_api::middleware::auth_guard::{verify_access, AuthUser};
use rust_api::registers::*;
use rust_api::returns::*;
use rust_api::sync::engine::{process_sync_envelope, Actor};
use rust_api::sync::{SyncEvent, SyncIngestResult};
use serde_json::{json, Value};
use sqlx::PgPool;
use uuid::Uuid;

struct Shop {
    state: Arc<AppState>,
    pool: PgPool,
    store: Uuid,
    cashier: Uuid,
}

macro_rules! shop {
    () => {
        match Shop::open().await {
            Some(shop) => shop,
            None => return eprintln!("SKIP: no test database"),
        }
    };
}

impl Shop {
    async fn open() -> Option<Self> {
        let state = common::test_state().await?;
        let pool = state.pool.clone().unwrap();
        let store = common::make_store(&pool).await;
        let cashier = common::make_cashier(&pool, store).await;
        Some(Self { state, pool, store, cashier })
    }

    fn st(&self) -> State<Arc<AppState>> {
        State(self.state.clone())
    }

    fn user(&self) -> AuthUser {
        common::auth_for(self.cashier, "CASHIER")
    }

    fn request(&self, lines: &[(&str, f64, f64)]) -> CreateSaleRequest {
        CreateSaleRequest {
            bill_no: format!("T-{}", Uuid::new_v4().simple()),
            counter_id: "WEB-01".into(),
            customer_name: None,
            customer_phone: None,
            customer_id: None,
            discount_amount: None,
            payment_method: Some("CASH".into()),
            payment_split: None,
            register_session_id: None,
            terminal_code: None,
            items: lines
                .iter()
                .map(|(sku, quantity, unit_price)| CreateSaleItem {
                    sku: sku.to_string(),
                    product_name: "x".into(),
                    quantity: *quantity,
                    unit_price: *unit_price,
                    discount_amount: None,
                })
                .collect(),
        }
    }

    async fn sell(&self, req: CreateSaleRequest) -> Result<SaleResponse, AppError> {
        create_sale(self.st(), self.user(), Json(req)).await.map(|r| r.0.data)
    }

    async fn give_back(&self, sale: &SaleResponse, quantity: f64, method: Option<&str>) -> Result<ReturnResponse, AppError> {
        create_return(
            self.st(),
            self.user(),
            Json(CreateReturnRequest {
                original_sale_id: sale.sale.id,
                return_type: None,
                refund_method: method.map(Into::into),
                reason: None,
                items: vec![CreateReturnItem { sale_item_id: sale.items[0].id, quantity, reason: None }],
            }),
        )
        .await
        .map(|r| r.0.data)
    }

    async fn push(&self, id: &str, kind: &str, payload: Value, at: &str, can_adjust_stock: bool) -> SyncIngestResult {
        let event = SyncEvent {
            event_id: id.into(),
            device_id: "device".into(),
            event_type: kind.into(),
            payload,
            occurred_at: at.into(),
        };
        process_sync_envelope(&self.state, vec![event], Actor { user_id: self.cashier, can_adjust_stock }).await.unwrap()
    }

    async fn stock(&self, id: Uuid) -> f64 {
        self.number("SELECT stock_quantity FROM products WHERE id = $1", id).await
    }

    async fn number(&self, sql: &str, id: Uuid) -> f64 {
        sqlx::query_scalar(sql).bind(id).fetch_one(&self.pool).await.unwrap()
    }

    async fn batch(&self, product: Uuid, qty: f64, expiry: Option<&str>, cost: f64) -> Uuid {
        sqlx::query_scalar(
            "INSERT INTO inventory_batches (product_id, batch_no, quantity_on_hand, mrp, cost_price, expiry_date) \
             VALUES ($1, 'B', $2, 100, $4, $3::text::date) RETURNING id",
        )
        .bind(product)
        .bind(qty)
        .bind(expiry)
        .bind(cost)
        .fetch_one(&self.pool)
        .await
        .unwrap()
    }
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 0.005
}

fn offline_bill(bill_no: &str, counter: &str, sku: &str, quantity: f64) -> Value {
    let total = 100.0 * quantity;
    let taxable = (total / 1.18 * 100.0).round() / 100.0;
    let sgst = (((total - taxable) * 100.0).round() / 2.0).floor() / 100.0;
    json!({
        "bill_no": bill_no, "device_id": counter,
        "subtotal": total, "discount_amount": 0, "taxable_amount": taxable,
        "cgst_amount": total - taxable - sgst, "sgst_amount": sgst, "grand_total": total,
        "payment_split": { "cash": total, "card": 0, "upi": 0, "credit": 0 },
        "items": [{ "sku": sku, "name": sku, "quantity": quantity, "unit_price": 100, "discount_amount": 0,
                    "gst_rate": 18, "line_total": total }],
    })
}

// ── Billing ─────────────────────────────────────────────────────────────────

#[tokio::test]
async fn shelf_price_already_includes_gst() {
    let shop = shop!();
    let (_, sku) = common::make_product(&shop.pool, 10.0).await;
    let sale = shop.sell(shop.request(&[(&sku, 1.0, 100.0)])).await.unwrap().sale;
    assert!(near(sale.grand_total, 100.0), "₹100 on the shelf is ₹100 at the till");
    assert!(near(sale.tax_amount, 15.25));
}

#[tokio::test]
async fn bill_discount_lowers_tax_and_total() {
    let shop = shop!();
    let (_, sku) = common::make_product(&shop.pool, 10.0).await;
    let mut req = shop.request(&[(&sku, 2.0, 100.0)]);
    req.discount_amount = Some(82.0);
    let sale = shop.sell(req).await.unwrap().sale;
    assert!(near(sale.grand_total, 118.0));
    assert!(near(sale.tax_amount, 18.0));
}

#[tokio::test]
async fn cashier_cannot_change_the_price_or_the_name_on_the_bill() {
    let shop = shop!();
    let (_, sku) = common::make_product(&shop.pool, 10.0).await;
    let cheap = shop.sell(shop.request(&[(&sku, 1.0, 1.0)])).await;
    assert!(matches!(cheap, Err(AppError::Conflict(_))));
    let sale = shop.sell(shop.request(&[(&sku, 1.0, 100.0)])).await.unwrap().sale;
    assert_eq!(sale.cashier_id, shop.cashier, "cashier comes from the login, not the request");
}

#[tokio::test]
async fn payments_must_match_the_bill() {
    let shop = shop!();
    let (_, sku) = common::make_product(&shop.pool, 10.0).await;
    let mut req = shop.request(&[(&sku, 1.0, 100.0)]);
    req.payment_split = Some(json!({ "cash": 60.0 }));
    assert!(matches!(shop.sell(req).await, Err(AppError::BadRequest(_))));
}

#[tokio::test]
async fn part_credit_goes_on_the_customers_tab_up_to_their_limit() {
    let shop = shop!();
    let (_, sku) = common::make_product(&shop.pool, 100.0).await;
    let customer = common::make_customer(&shop.pool).await;
    sqlx::query("UPDATE customers SET credit_limit = 1000 WHERE id = $1").bind(customer).execute(&shop.pool).await.unwrap();

    let bill = || {
        let mut req = shop.request(&[(&sku, 10.0, 100.0)]);
        req.customer_id = Some(customer);
        req.payment_split = Some(json!({ "cash": 200.0, "credit": 800.0 }));
        req
    };
    let sale = shop.sell(bill()).await.unwrap().sale;
    assert_eq!((sale.payment_method.as_deref(), sale.payment_status.as_str()), (Some("MIXED"), "PARTIAL"));
    let balance = "SELECT balance::float8 FROM customers WHERE id = $1";
    assert!(near(shop.number(balance, customer).await, 800.0));

    assert!(matches!(shop.sell(bill()).await, Err(AppError::Conflict(_))), "₹1,600 is over the ₹1,000 limit");
    assert!(near(shop.number(balance, customer).await, 800.0), "a refused bill leaves no trace");
}

#[tokio::test]
async fn two_tills_cannot_both_sell_the_last_unit() {
    let shop = shop!();
    let (product, sku) = common::make_product(&shop.pool, 1.0).await;
    let (a, b) = tokio::join!(
        shop.sell(shop.request(&[(&sku, 1.0, 100.0)])),
        shop.sell(shop.request(&[(&sku, 1.0, 100.0)])),
    );
    assert_eq!(a.is_ok() as u8 + b.is_ok() as u8, 1);
    assert!(near(shop.stock(product).await, 0.0));
}

#[tokio::test]
async fn opposite_baskets_do_not_deadlock() {
    let shop = shop!();
    let (_, a) = common::make_product(&shop.pool, 500.0).await;
    let (_, b) = common::make_product(&shop.pool, 500.0).await;
    for _ in 0..15 {
        let (x, y) = tokio::join!(
            shop.sell(shop.request(&[(&a, 1.0, 100.0), (&b, 1.0, 100.0)])),
            shop.sell(shop.request(&[(&b, 1.0, 100.0), (&a, 1.0, 100.0)])),
        );
        x.unwrap();
        y.unwrap();
    }
}

#[tokio::test]
async fn cancelling_twice_restocks_once() {
    let shop = shop!();
    let (product, sku) = common::make_product(&shop.pool, 10.0).await;
    let sale = shop.sell(shop.request(&[(&sku, 2.0, 100.0)])).await.unwrap();
    assert!(cancel_sale(shop.st(), shop.user(), Path(sale.sale.id)).await.is_ok());
    assert!(cancel_sale(shop.st(), shop.user(), Path(sale.sale.id)).await.is_err());
    assert!(near(shop.stock(product).await, 10.0));
}

// ── Returns ─────────────────────────────────────────────────────────────────

#[tokio::test]
async fn walk_in_customers_can_return_goods() {
    let shop = shop!();
    let (product, sku) = common::make_product(&shop.pool, 10.0).await;
    let sale = shop.sell(shop.request(&[(&sku, 3.0, 100.0)])).await.unwrap();

    let first = shop.give_back(&sale, 1.0, None).await.unwrap();
    assert!(near(first.return_record.grand_total, 100.0));
    assert_eq!(first.return_record.refund_method.as_deref(), Some("CASH"));
    assert!(near(shop.stock(product).await, 8.0));

    let status = |id| sqlx::query_scalar::<_, String>("SELECT return_status FROM sales WHERE id = $1").bind(id);
    assert_eq!(status(sale.sale.id).fetch_one(&shop.pool).await.unwrap(), "PARTIAL");
    shop.give_back(&sale, 2.0, None).await.unwrap();
    assert_eq!(status(sale.sale.id).fetch_one(&shop.pool).await.unwrap(), "FULL");
}

#[tokio::test]
async fn nobody_can_return_more_than_they_bought() {
    let shop = shop!();
    let (product, sku) = common::make_product(&shop.pool, 10.0).await;
    let sale = shop.sell(shop.request(&[(&sku, 1.0, 100.0)])).await.unwrap();
    assert!(matches!(shop.give_back(&sale, 5.0, None).await, Err(AppError::Conflict(_))));

    let (a, b) = tokio::join!(shop.give_back(&sale, 1.0, None), shop.give_back(&sale, 1.0, None));
    assert_eq!(a.is_ok() as u8 + b.is_ok() as u8, 1, "same item, two counters, one refund");
    assert!(near(shop.stock(product).await, 10.0));
}

#[tokio::test]
async fn piecewise_refunds_add_up_to_the_price_paid() {
    let shop = shop!();
    let (_, sku) = common::make_product(&shop.pool, 10.0).await;
    let mut req = shop.request(&[(&sku, 3.0, 100.0)]);
    req.discount_amount = Some(0.01 + 200.0); // ₹99.99 for three: not divisible
    let sale = shop.sell(req).await.unwrap();
    let mut refunded = 0.0;
    for _ in 0..3 {
        refunded += shop.give_back(&sale, 1.0, None).await.unwrap().return_record.grand_total;
    }
    assert!(near(refunded, sale.sale.grand_total), "{refunded} vs {}", sale.sale.grand_total);
}

// ── Stock ───────────────────────────────────────────────────────────────────

#[tokio::test]
async fn expired_batches_are_never_sold() {
    let shop = shop!();
    let (product, sku) = common::make_product(&shop.pool, 10.0).await;
    let old = shop.batch(product, 6.0, Some("2020-01-01"), 60.0).await;
    let fresh = shop.batch(product, 4.0, Some("2099-01-01"), 60.0).await;
    let on_hand = "SELECT quantity_on_hand FROM inventory_batches WHERE id = $1";

    shop.sell(shop.request(&[(&sku, 3.0, 100.0)])).await.unwrap();
    assert!(near(shop.number(on_hand, old).await, 6.0));
    assert!(near(shop.number(on_hand, fresh).await, 1.0));
    assert!(shop.sell(shop.request(&[(&sku, 2.0, 100.0)])).await.is_err(), "only 1 sellable unit is left");
}

#[tokio::test]
async fn write_offs_come_out_of_batches_too() {
    let shop = shop!();
    let (product, _) = common::make_product(&shop.pool, 10.0).await;
    shop.batch(product, 10.0, None, 60.0).await;
    let manager = common::auth_for(shop.cashier, "MANAGER");
    let _ = rust_api::inventory::adjust_inventory(
        shop.st(),
        manager,
        Json(rust_api::inventory::InventoryAdjustRequest { product_id: product, adjustment_qty: -4.0, reason: "DAMAGE".into() }),
    )
    .await
    .unwrap();
    let in_batches = "SELECT SUM(quantity_on_hand) FROM inventory_batches WHERE product_id = $1";
    assert!(near(shop.stock(product).await, 6.0) && near(shop.number(in_batches, product).await, 6.0));
}

// ── Offline sync ────────────────────────────────────────────────────────────

#[tokio::test]
async fn a_failed_event_is_reported_and_can_be_sent_again() {
    let shop = shop!();
    let sku = format!("LATE-{}", Uuid::new_v4().simple());
    let id = Uuid::new_v4().to_string();
    let scan = json!({ "sku": sku, "quantity": 5 });

    let first = shop.push(&id, "INVENTORY_SCANNED", scan.clone(), "2026-01-15T10:00:00Z", true).await;
    assert_eq!((first.failed, first.status.as_str(), first.results[0].status), (1, "partial", "failed"));

    let product: Uuid = sqlx::query_scalar("INSERT INTO products (sku, name, mrp, cost_price) VALUES ($1, 'Late', 10, 5) RETURNING id")
        .bind(&sku)
        .fetch_one(&shop.pool)
        .await
        .unwrap();
    let again = shop.push(&id, "INVENTORY_SCANNED", scan.clone(), "2026-01-15T10:00:00Z", true).await;
    assert_eq!(again.results[0].status, "processed");
    let third = shop.push(&id, "INVENTORY_SCANNED", scan, "2026-01-15T10:00:00Z", true).await;
    assert_eq!(third.results[0].status, "duplicate");
    assert!(near(shop.stock(product).await, 5.0), "applied exactly once");
}

#[tokio::test]
async fn parallel_resends_bill_once() {
    let shop = shop!();
    let (product, sku) = common::make_product(&shop.pool, 50.0).await;
    let id = Uuid::new_v4().to_string();
    let bill = offline_bill(&format!("P1/{}", &id[..8]), "POS-01", &sku, 2.0);
    let at = "2026-01-15T10:00:00Z";
    let (a, b, c) = tokio::join!(
        shop.push(&id, "SALE_CREATED", bill.clone(), at, false),
        shop.push(&id, "SALE_CREATED", bill.clone(), at, false),
        shop.push(&id, "SALE_CREATED", bill.clone(), at, false),
    );
    assert_eq!(a.processed + b.processed + c.processed, 1);
    assert_eq!(a.failed + b.failed + c.failed, 0);
    assert!(near(shop.stock(product).await, 48.0));
}

#[tokio::test]
async fn offline_bills_survive_clashing_numbers_and_missing_stock() {
    let shop = shop!();
    let (product, sku) = common::make_product(&shop.pool, 3.0).await;
    let no = format!("P1/{}", &Uuid::new_v4().simple().to_string()[..8]);
    for quantity in [1.0, 4.0] {
        let id = Uuid::new_v4().to_string();
        let result = shop.push(&id, "SALE_CREATED", offline_bill(&no, "POS-01", &sku, quantity), "2026-01-15T10:00:00Z", false).await;
        assert_eq!(result.processed, 1, "{:?}", result.results);
    }
    assert!(near(shop.stock(product).await, -2.0), "the shortage is visible, not hidden");
    let flags: Vec<String> = sqlx::query_scalar("SELECT action FROM audit_logs WHERE user_id = $1 ORDER BY action")
        .bind(shop.cashier)
        .fetch_all(&shop.pool)
        .await
        .unwrap();
    assert_eq!(flags, ["BILL_NUMBER_CLASH", "STOCK_SHORTFALL"]);
}

#[tokio::test]
async fn a_reused_bill_number_is_a_conflict_not_a_crash() {
    let shop = shop!();
    let (_, sku) = common::make_product(&shop.pool, 10.0).await;
    let mut first = shop.request(&[(&sku, 1.0, 100.0)]);
    let mut second = shop.request(&[(&sku, 1.0, 100.0)]);
    first.bill_no = format!("DUP-{}", Uuid::new_v4());
    second.bill_no = first.bill_no.clone();
    shop.sell(first).await.unwrap();
    assert!(matches!(shop.sell(second).await, Err(AppError::Conflict(_))));
}

#[tokio::test]
async fn an_offline_credit_bill_is_kept_even_over_the_limit() {
    let shop = shop!();
    let (_, sku) = common::make_product(&shop.pool, 10.0).await;
    let customer = common::make_customer(&shop.pool).await;
    sqlx::query("UPDATE customers SET credit_limit = 50 WHERE id = $1").bind(customer).execute(&shop.pool).await.unwrap();
    let id = Uuid::new_v4().to_string();
    let mut bill = offline_bill(&format!("P2/{}", &id[..8]), "POS-01", &sku, 1.0);
    bill["customer_id"] = json!(customer);
    bill["payment_split"] = json!({ "credit": 100.0 });
    let result = shop.push(&id, "SALE_CREATED", bill, "2026-01-15T10:00:00Z", false).await;
    assert_eq!(result.processed, 1, "{:?}", result.results);
    let balance: f64 = sqlx::query_scalar("SELECT balance::float8 FROM customers WHERE id = $1")
        .bind(customer)
        .fetch_one(&shop.pool)
        .await
        .unwrap();
    assert!(near(balance, 100.0), "the goods are gone, so the debt must be on record");
}

#[tokio::test]
async fn an_offline_bill_keeps_its_date_cashier_and_shift() {
    let shop = shop!();
    let (_, sku) = common::make_product(&shop.pool, 10.0).await;
    let (_, terminal) = common::make_terminal(&shop.pool, shop.store).await;
    let shift = open_register(
        shop.st(),
        shop.user(),
        Json(OpenRegisterRequest { opening_cash: Some(500.0), terminal_code: Some(terminal.clone()), store_id: None, notes: None }),
    )
    .await
    .unwrap()
    .0
    .data;

    let at = chrono::Utc::now();
    let mut bill = offline_bill(&format!("P1/{}", &Uuid::new_v4().simple().to_string()[..8]), &terminal, &sku, 4.0);
    bill["cashier_id"] = json!(shop.cashier);
    let id = Uuid::new_v4().to_string();
    shop.push(&id, "SALE_CREATED", bill, &at.to_rfc3339(), false).await;

    let (cashier, session, minutes): (Uuid, Option<Uuid>, f64) = sqlx::query_as(
        "SELECT cashier_id, register_session_id, ABS(EXTRACT(EPOCH FROM created_at - $2))::float8 FROM sales WHERE cashier_id = $1",
    )
    .bind(shop.cashier)
    .bind(at)
    .fetch_one(&shop.pool)
    .await
    .unwrap();
    assert_eq!((cashier, session), (shop.cashier, Some(shift.id)));
    assert!(minutes < 1.0);

    let detail = get_register(shop.st(), Path(shift.id)).await.unwrap().0.data;
    assert!(near(detail.breakdown.expected_cash, 900.0), "₹500 float + ₹400 counter sale");
}

#[tokio::test]
async fn phone_audits_work_and_need_permission() {
    let shop = shop!();
    let (product, _) = common::make_product(&shop.pool, 10.0).await;
    // Older app versions send the phone's id here, not a user's.
    let audit = json!({ "product_id": product, "adjustment_qty": -3, "adjusted_by": Uuid::new_v4() });
    let at = "2026-01-15T10:00:00Z";
    let denied = shop.push(&Uuid::new_v4().to_string(), "STOCK_ADJUSTED", audit.clone(), at, false).await;
    assert_eq!(denied.failed, 1);
    let done = shop.push(&Uuid::new_v4().to_string(), "STOCK_ADJUSTED", audit, at, true).await;
    assert_eq!(done.processed, 1);
    assert!(near(shop.stock(product).await, 7.0));
}

// ── Reports ─────────────────────────────────────────────────────────────────

#[tokio::test]
async fn profit_counts_each_bill_once_without_gst() {
    let shop = shop!();
    let mut skus = Vec::new();
    for _ in 0..3 {
        skus.push(common::make_product(&shop.pool, 10.0).await.1);
    }
    let lines: Vec<_> = skus.iter().map(|s| (s.as_str(), 1.0, 100.0)).collect();
    let sale = shop.sell(shop.request(&lines)).await.unwrap();
    // Give the bill a month of its own so other tests cannot disturb the sums.
    let year = 1000 + (sale.sale.id.as_u128() % 900) as i32;
    sqlx::query("UPDATE sales SET created_at = make_timestamptz($2, 6, 15, 12, 0, 0) WHERE id = $1")
        .bind(sale.sale.id)
        .bind(year)
        .execute(&shop.pool)
        .await
        .unwrap();

    let query = rust_api::reports::DateRangeQuery {
        from: Some(format!("{year}-06-01")),
        to: Some(format!("{year}-06-30")),
        limit: None,
    };
    let row = &rust_api::reports::profit_report(shop.st(), Query(query)).await.unwrap().0.data[0];
    assert!(near(row.gross_revenue, 300.0));
    assert!(near(row.net_revenue, 254.25), "GST belongs to the government, got {}", row.net_revenue);
    assert!(near(row.gross_profit, 74.25), "254.25 − 180 cost, got {}", row.gross_profit);
}

#[tokio::test]
async fn cost_is_frozen_when_the_item_is_sold() {
    let shop = shop!();
    let (product, sku) = common::make_product(&shop.pool, 10.0).await;
    shop.batch(product, 2.0, Some("2098-01-01"), 40.0).await;
    shop.batch(product, 8.0, Some("2099-01-01"), 70.0).await;
    let sale = shop.sell(shop.request(&[(&sku, 4.0, 100.0)])).await.unwrap();
    sqlx::query("UPDATE products SET cost_price = 999 WHERE id = $1").bind(product).execute(&shop.pool).await.unwrap();
    let cost = shop.number("SELECT unit_cost FROM sale_items WHERE id = $1", sale.items[0].id).await;
    assert!(near(cost, 55.0), "2 units at ₹40 + 2 at ₹70, got {cost}");
}

#[tokio::test]
async fn sales_can_be_filtered_by_date() {
    let shop = shop!();
    let (_, sku) = common::make_product(&shop.pool, 10.0).await;
    let sale = shop.sell(shop.request(&[(&sku, 1.0, 100.0)])).await.unwrap();
    let list = |from: &str, to: &str| {
        let q = json!({ "from": from, "to": to, "cashier_id": shop.cashier });
        list_sales(shop.st(), Query(serde_json::from_value(q).unwrap()))
    };
    let today: String = sqlx::query_scalar("SELECT CURRENT_DATE::text").fetch_one(&shop.pool).await.unwrap();
    let found = list(&today, &today).await.unwrap().0.data;
    assert_eq!(found.iter().map(|s| s.id).collect::<Vec<_>>(), [sale.sale.id]);
    assert!(list("2020-01-01", "2020-01-31").await.unwrap().0.data.is_empty());
    assert!(matches!(list("yesterday", &today).await, Err(AppError::BadRequest(_))));
}

#[tokio::test]
async fn products_are_found_by_any_of_their_barcodes() {
    let shop = shop!();
    let (product, _) = common::make_product(&shop.pool, 1.0).await;
    let code = Uuid::new_v4().simple().to_string();
    sqlx::query("INSERT INTO product_barcodes (product_id, barcode) VALUES ($1, $2)")
        .bind(product)
        .bind(&code)
        .execute(&shop.pool)
        .await
        .unwrap();
    let found = rust_api::products::get_product_by_barcode(shop.st(), Path(code)).await.unwrap().0.data;
    assert_eq!(found.id, product);
}

// ── Access ──────────────────────────────────────────────────────────────────

#[tokio::test]
async fn sessions_end_on_logout_and_refresh_tokens_are_not_logins() {
    let shop = shop!();
    let hash = auth::hash_password("correct horse").unwrap();
    let username: String = sqlx::query_scalar("UPDATE users SET password_hash = $2 WHERE id = $1 RETURNING username")
        .bind(shop.cashier)
        .bind(hash)
        .fetch_one(&shop.pool)
        .await
        .unwrap();
    let login = auth::login(shop.st(), Json(LoginRequest { username, password: "correct horse".into() })).await.unwrap().0;

    let secret = &shop.state.config.jwt_secret;
    let claims = verify_access(&login.access_token, secret).unwrap();
    assert!(verify_access(&login.refresh_token, secret).is_err());

    let renew = |token: &str| auth::refresh(shop.st(), Json(RefreshRequest { refresh_token: token.into() }));
    assert!(renew(&login.access_token).await.is_err());
    assert!(renew(&login.refresh_token).await.is_ok());

    let body = Some(Json(LogoutRequest { refresh_token: Some(login.refresh_token.clone()) }));
    let _ = auth::logout(shop.st(), AuthUser { claims }, body).await.unwrap();
    assert!(renew(&login.refresh_token).await.is_err());
}

#[tokio::test]
async fn disabled_and_stripped_users_are_locked_out() {
    use rust_api::middleware::rbac::allows;
    let shop = shop!();
    let id = shop.cashier.to_string();
    assert!(allows(&shop.state, &id, "BILL_CREATE").await.unwrap());

    sqlx::query(
        "INSERT INTO user_permissions (user_id, permission_id, granted) \
         SELECT $1, rp.permission_id, FALSE FROM role_permissions rp JOIN roles r ON r.id = rp.role_id WHERE r.name = 'CASHIER'",
    )
    .bind(shop.cashier)
    .execute(&shop.pool)
    .await
    .unwrap();
    rust_api::middleware::rbac::invalidate_user(&id).await;
    for permission in ["BILL_CREATE", "USER_MANAGE"] {
        assert!(!allows(&shop.state, &id, permission).await.unwrap(), "no permissions must mean no access");
    }

    sqlx::query("UPDATE users SET is_active = FALSE WHERE id = $1").bind(shop.cashier).execute(&shop.pool).await.unwrap();
    rust_api::middleware::rbac::invalidate_user(&id).await;
    assert!(allows(&shop.state, &id, "BILL_CREATE").await.is_err());
}

#[tokio::test]
async fn weighed_stock_does_not_drift() {
    let shop = shop!();
    let (product, sku) = common::make_product(&shop.pool, 10.0).await;
    sqlx::query("UPDATE products SET is_weighted = TRUE, quantity_precision = 3 WHERE id = $1").bind(product).execute(&shop.pool).await.unwrap();
    for _ in 0..30 {
        shop.sell(shop.request(&[(&sku, 0.1, 100.0)])).await.unwrap();
    }
    assert_eq!(shop.stock(product).await, 7.0, "not 6.999999999999997");
}
