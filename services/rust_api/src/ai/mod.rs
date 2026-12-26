use std::sync::Arc;

use axum::{extract::State, Json, Router};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;

use crate::common::errors::require_pool;
use crate::common::response::ApiResponse;
use crate::config::AppState;

pub fn router() -> Router<Arc<AppState>> {
    Router::new().route("/ai/chat", axum::routing::post(chat))
}

#[derive(Debug, Deserialize)]
pub struct ChatRequest {
    pub message: String,
}

#[derive(Debug, Serialize)]
pub struct ChatResponse {
    pub response: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub actions: Option<Vec<ActionSuggestion>>,
}

#[derive(Debug, Serialize)]
pub struct ActionSuggestion {
    #[serde(rename = "type")]
    pub action_type: String,
    pub label: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub params: Option<serde_json::Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dangerous: Option<bool>,
}

pub async fn chat(
    State(state): State<Arc<AppState>>,
    Json(req): Json<ChatRequest>,
) -> Result<Json<ApiResponse<ChatResponse>>, crate::common::errors::AppError> {
    let pool = require_pool(&state.pool)?;
    let msg = req.message.to_lowercase().trim().to_string();

    let response = match classify_intent(&msg) {
        Intent::LowStock => handle_low_stock(pool).await?,
        Intent::TodaySales => handle_today_sales(pool).await?,
        Intent::ProductSearch(name) => handle_product_search(pool, &name).await?,
        Intent::StockOf(name) => handle_stock_of(pool, &name).await?,
        Intent::TopSelling => handle_top_selling(pool).await?,
        Intent::ExpiringSoon => handle_expiring(pool).await?,
        Intent::Suppliers => handle_suppliers(pool).await?,
        Intent::DailySummary => handle_daily_summary(pool).await?,
        Intent::SalesByPayment(method) => handle_sales_by_payment(pool, &method).await?,
        Intent::ProductCount => handle_product_count(pool).await?,
        Intent::Open(feature) => handle_open(&feature).await?,
        Intent::Help => help_text(),
        Intent::Unknown => fallback(&msg),
    };

    Ok(ApiResponse::ok(response))
}

#[derive(Debug)]
enum Intent {
    LowStock,
    TodaySales,
    ProductSearch(String),
    StockOf(String),
    TopSelling,
    ExpiringSoon,
    Suppliers,
    DailySummary,
    SalesByPayment(String),
    ProductCount,
    Open(String),
    Help,
    Unknown,
}

fn classify_intent(msg: &str) -> Intent {
    if msg.contains("low stock") || msg.contains("out of stock") || msg.contains("less stock") {
        return Intent::LowStock;
    }
    if (msg.contains("today") && msg.contains("sale")) || msg == "today's sales" || msg == "todays sales" {
        return Intent::TodaySales;
    }
    if msg.contains("top selling") || msg.contains("best selling") || msg.contains("most sold") {
        return Intent::TopSelling;
    }
    if msg.contains("expir") {
        return Intent::ExpiringSoon;
    }
    if msg.contains("supplier") || msg.contains("vendor") {
        return Intent::Suppliers;
    }
    if msg.contains("summary") || msg.contains("overview") || msg == "daily summary" {
        return Intent::DailySummary;
    }
    if msg.contains("product count") || msg.contains("how many product") || msg.contains("total product") || msg.contains("number of product") {
        return Intent::ProductCount;
    }
    if msg.contains("help") || msg == "?" || msg == "/help" {
        return Intent::Help;
    }
    if msg.starts_with("stock of ") || msg.starts_with("stock for ") {
        let name = msg
            .trim_start_matches("stock of ")
            .trim_start_matches("stock for ")
            .trim()
            .to_string();
        return Intent::StockOf(name);
    }
    if msg.starts_with("search ") || msg.starts_with("find ") || msg.starts_with("look up ") {
        let name = msg
            .trim_start_matches("search ")
            .trim_start_matches("find ")
            .trim_start_matches("look up ")
            .trim()
            .to_string();
        return Intent::ProductSearch(name);
    }
    if msg.contains("cash") || msg.contains("upi") || msg.contains("card") {
        let method = if msg.contains("cash") {
            "CASH"
        } else if msg.contains("upi") {
            "UPI"
        } else {
            "CARD"
        };
        if msg.contains("sale") {
            return Intent::SalesByPayment(method.to_string());
        }
    }
    for prefix in ["open ", "go to ", "navigate to ", "take me to ", "show me the page for "] {
        if msg.starts_with(prefix) {
            let feature = msg
                .trim_start_matches(prefix)
                .trim()
                .trim_start_matches("the ")
                .trim();
            if !feature.is_empty() {
                return Intent::Open(feature.to_string());
            }
        }
    }
    if msg.contains("sale") && !msg.contains("return") {
        return Intent::DailySummary;
    }
    Intent::Unknown
}

#[derive(FromRow)]
struct ProductRow {
    name: String,
    sku: String,
    barcode: Option<String>,
    selling_price: f64,
    stock_quantity: f64,
}

async fn handle_low_stock(pool: &sqlx::PgPool) -> Result<ChatResponse, crate::common::errors::AppError> {
    let rows = sqlx::query_as::<_, ProductRow>(
        r#"SELECT name, sku, barcode, selling_price, stock_quantity
           FROM products WHERE is_active = TRUE AND stock_quantity <= GREATEST(min_stock_level, 5)
           ORDER BY stock_quantity ASC LIMIT 15"#,
    )
    .fetch_all(pool)
    .await?;

    if rows.is_empty() {
        return Ok(ChatResponse {
            response: "All products are well-stocked (above 5 units). No low-stock alerts right now.".to_string(),
            actions: None,
        });
    }

    let mut text = format!("**Low Stock Alert** ({} product(s) ≤ 5 units):\n\n", rows.len());
    for r in &rows {
        let barcode_str = r.barcode.as_deref().unwrap_or("-");
        text += &format!("• **{}** [{}] — {} units — ₹{:.0}\n", r.name, barcode_str, r.stock_quantity, r.selling_price);
    }

    Ok(ChatResponse {
        response: text,
        actions: Some(vec![ActionSuggestion {
            action_type: "navigate".to_string(),
            label: "View Inventory".to_string(),
            params: Some(serde_json::json!({"path": "/inventory"})),
            dangerous: None,
        }]),
    })
}

async fn handle_today_sales(pool: &sqlx::PgPool) -> Result<ChatResponse, crate::common::errors::AppError> {
    let summary: (Option<i64>, Option<f64>) = sqlx::query_as(
        r#"SELECT COUNT(*)::bigint, COALESCE(SUM(grand_total)::float8, 0.0)
           FROM sales WHERE DATE(created_at) = CURRENT_DATE AND payment_status <> 'REFUNDED'"#,
    )
    .fetch_one(pool)
    .await?;

    let (count, total) = summary;
    let count = count.unwrap_or(0);
    let total = total.unwrap_or(0.0);

    #[derive(FromRow)]
    struct PayRow { cash: f64, upi: f64, card: f64 }

    let pay = sqlx::query_as::<_, PayRow>(
        r#"SELECT
             COALESCE(SUM((payment_split->>'cash')::numeric)::float8, 0.0) AS cash,
             COALESCE(SUM((payment_split->>'upi')::numeric)::float8, 0.0) AS upi,
             COALESCE(SUM((payment_split->>'card')::numeric)::float8, 0.0) AS card
           FROM sales WHERE DATE(created_at) = CURRENT_DATE AND payment_status <> 'REFUNDED'"#,
    )
    .fetch_one(pool)
    .await?;

    let mut text = format!("**Today's Sales**\n\n• Bills: **{}**\n• Revenue: **₹{:.2}**\n", count, total);
    text += "\n**By Payment Method:**\n";
    text += &format!("• CASH: ₹{:.2}\n• UPI: ₹{:.2}\n• CARD: ₹{:.2}\n", pay.cash, pay.upi, pay.card);

    Ok(ChatResponse {
        response: text,
        actions: Some(vec![ActionSuggestion {
            action_type: "navigate".to_string(),
            label: "View Sales".to_string(),
            params: Some(serde_json::json!({"path": "/sales"})),
            dangerous: None,
        }]),
    })
}

async fn handle_product_search(pool: &sqlx::PgPool, name: &str) -> Result<ChatResponse, crate::common::errors::AppError> {
    let pattern = format!("%{}%", name);
    let rows = sqlx::query_as::<_, ProductRow>(
        r#"SELECT name, sku, barcode, selling_price, stock_quantity
           FROM products WHERE is_active = TRUE
             AND (name ILIKE $1 OR sku ILIKE $1 OR barcode ILIKE $1)
           ORDER BY name ASC LIMIT 10"#,
    )
    .bind(&pattern)
    .fetch_all(pool)
    .await?;

    if rows.is_empty() {
        return Ok(ChatResponse {
            response: format!("No products found matching **\"{}\"**. Try a different search term.", name),
            actions: None,
        });
    }

    let mut text = format!("**Search Results for \"{}\"** ({} found):\n\n", name, rows.len());
    for r in &rows {
        let barcode_str = r.barcode.as_deref().unwrap_or("-");
        text += &format!("• **{}** [{}] — ₹{:.2} — {} units in stock\n", r.name, barcode_str, r.selling_price, r.stock_quantity);
    }

    Ok(ChatResponse { response: text, actions: None })
}

async fn handle_stock_of(pool: &sqlx::PgPool, name: &str) -> Result<ChatResponse, crate::common::errors::AppError> {
    let pattern = format!("%{}%", name);
    let rows = sqlx::query_as::<_, ProductRow>(
        r#"SELECT name, sku, barcode, selling_price, stock_quantity
           FROM products WHERE is_active = TRUE
             AND (name ILIKE $1 OR sku ILIKE $1 OR barcode ILIKE $1)
           ORDER BY name ASC LIMIT 5"#,
    )
    .bind(&pattern)
    .fetch_all(pool)
    .await?;

    if rows.is_empty() {
        return Ok(ChatResponse {
            response: format!("No product found matching **\"{}\"**.", name),
            actions: None,
        });
    }

    let mut text = String::new();
    for r in &rows {
        let stock_label = if r.stock_quantity == 0.0 {
            "**OUT OF STOCK**"
        } else if r.stock_quantity <= 5.0 {
            "⚠ Low"
        } else {
            "✓ OK"
        };
        text += &format!("**{}** [{}]\n• Price: ₹{:.2}\n• Stock: {} units {}\n\n",
            r.name, r.sku, r.selling_price, r.stock_quantity, stock_label);
    }

    Ok(ChatResponse { response: text, actions: None })
}

async fn handle_top_selling(pool: &sqlx::PgPool) -> Result<ChatResponse, crate::common::errors::AppError> {
    #[derive(FromRow)]
    struct TopRow {
        product_name: String,
        total_qty: f64,
        total_revenue: f64,
    }

    let rows = sqlx::query_as::<_, TopRow>(
        r#"SELECT si.product_name, ROUND(SUM(si.quantity)::numeric, 2)::float8 AS total_qty, SUM(si.line_total)::float8 AS total_revenue
           FROM sale_items si
           JOIN sales s ON s.id = si.sale_id
           WHERE s.created_at >= NOW() - INTERVAL '30 days' AND s.payment_status <> 'REFUNDED'
           GROUP BY si.product_name ORDER BY total_qty DESC LIMIT 10"#,
    )
    .fetch_all(pool)
    .await?;

    if rows.is_empty() {
        return Ok(ChatResponse {
            response: "No sales data in the last 30 days.".to_string(),
            actions: None,
        });
    }

    let mut text = "**Top Selling Products (last 30 days):**\n\n".to_string();
    for (i, r) in rows.iter().enumerate() {
        text += &format!("{}. **{}** — {} units — ₹{:.2}\n", i + 1, r.product_name, r.total_qty, r.total_revenue);
    }

    Ok(ChatResponse { response: text, actions: None })
}

async fn handle_expiring(pool: &sqlx::PgPool) -> Result<ChatResponse, crate::common::errors::AppError> {
    #[derive(FromRow)]
    struct ExpRow {
        name: String,
        sku: String,
        expiry_date: chrono::NaiveDate,
        stock_quantity: f64,
    }

    // Expiry is tracked at the batch level (inventory_batches), not on products.
    let rows = sqlx::query_as::<_, ExpRow>(
        r#"SELECT p.name, p.sku, ib.expiry_date, ib.quantity_on_hand AS stock_quantity
           FROM inventory_batches ib
           JOIN products p ON p.id = ib.product_id
           WHERE ib.expiry_date IS NOT NULL
             AND ib.quantity_on_hand > 0
             AND ib.expiry_date <= CURRENT_DATE + INTERVAL '30 days'
           ORDER BY ib.expiry_date ASC LIMIT 15"#,
    )
    .fetch_all(pool)
    .await?;

    if rows.is_empty() {
        return Ok(ChatResponse {
            response: "No batches expiring in the next 30 days. All good!".to_string(),
            actions: None,
        });
    }

    let today = chrono::Utc::now().date_naive();
    let mut text = format!("**Expiring Batches** ({} batch(es)):\n\n", rows.len());
    for r in &rows {
        let label = if r.expiry_date <= today { "**EXPIRED**" } else { "" };
        text += &format!("• **{}** [{}] — expires {} — {} units on hand {}\n", r.name, r.sku, r.expiry_date, r.stock_quantity, label);
    }

    Ok(ChatResponse {
        response: text,
        actions: Some(vec![ActionSuggestion {
            action_type: "navigate".to_string(),
            label: "View Inventory".to_string(),
            params: Some(serde_json::json!({"path": "/inventory"})),
            dangerous: None,
        }]),
    })
}

async fn handle_suppliers(pool: &sqlx::PgPool) -> Result<ChatResponse, crate::common::errors::AppError> {
    #[derive(FromRow)]
    struct SupRow {
        name: String,
        phone: Option<String>,
        email: Option<String>,
    }

    let rows = sqlx::query_as::<_, SupRow>(
        r#"SELECT name, phone, email FROM suppliers WHERE is_active = TRUE ORDER BY name ASC LIMIT 20"#,
    )
    .fetch_all(pool)
    .await?;

    if rows.is_empty() {
        return Ok(ChatResponse {
            response: "No active suppliers found. Add suppliers from the Partners page.".to_string(),
            actions: None,
        });
    }

    let mut text = format!("**Suppliers** ({} active):\n\n", rows.len());
    for r in &rows {
        let contact = r.phone.as_deref().or(r.email.as_deref()).unwrap_or("no contact");
        text += &format!("• **{}** — {}\n", r.name, contact);
    }

    Ok(ChatResponse { response: text, actions: None })
}

async fn handle_daily_summary(pool: &sqlx::PgPool) -> Result<ChatResponse, crate::common::errors::AppError> {
    let sales: (Option<i64>, Option<f64>) = sqlx::query_as(
        r#"SELECT COUNT(*)::bigint, COALESCE(SUM(grand_total)::float8, 0.0)
           FROM sales WHERE DATE(created_at) = CURRENT_DATE AND payment_status <> 'REFUNDED'"#,
    )
    .fetch_one(pool)
    .await?;

    let purchases: (Option<i64>, Option<f64>) = sqlx::query_as(
        r#"SELECT COUNT(*)::bigint, COALESCE(SUM(grand_total)::float8, 0.0)
           FROM purchases WHERE DATE(created_at) = CURRENT_DATE"#,
    )
    .fetch_one(pool)
    .await?;

    let expenses: Option<f64> = sqlx::query_scalar(
        r#"SELECT COALESCE(SUM(amount)::float8, 0.0) FROM expenses WHERE DATE(created_at) = CURRENT_DATE"#,
    )
    .fetch_one(pool)
    .await?;

    let low_stock: i64 = sqlx::query_scalar(
        r#"SELECT COUNT(*) FROM products WHERE is_active = TRUE AND stock_quantity <= GREATEST(min_stock_level, 5)"#,
    )
    .fetch_one(pool)
    .await?;

    let (sale_count, sale_total) = sales;
    let (purch_count, purch_total) = purchases;
    let exp = expenses.unwrap_or(0.0);
    let sale_t = sale_total.unwrap_or(0.0);
    let purch_t = purch_total.unwrap_or(0.0);

    let text = format!(
        "**Daily Summary**\n\n\
         **Sales:** {} bills — ₹{:.2}\n\
         **Purchases:** {} — ₹{:.2}\n\
         **Expenses:** ₹{:.2}\n\
         **Cash flow:** ₹{:.2} (sales − purchases − expenses)\n\n\
         **Low Stock Items:** {} products ≤ 5 units",
        sale_count.unwrap_or(0), sale_t,
        purch_count.unwrap_or(0), purch_t,
        exp,
        sale_t - purch_t - exp,
        low_stock,
    );

    Ok(ChatResponse {
        response: text,
        actions: Some(vec![
            ActionSuggestion {
                action_type: "navigate".to_string(),
                label: "Sales Dashboard".to_string(),
                params: Some(serde_json::json!({"path": "/sales"})),
                dangerous: None,
            },
            ActionSuggestion {
                action_type: "navigate".to_string(),
                label: "P&L Report".to_string(),
                params: Some(serde_json::json!({"path": "/pl"})),
                dangerous: None,
            },
        ]),
    })
}

async fn handle_sales_by_payment(pool: &sqlx::PgPool, method: &str) -> Result<ChatResponse, crate::common::errors::AppError> {
    let result: (Option<i64>, Option<f64>) = sqlx::query_as(
        r#"SELECT COUNT(*)::bigint, COALESCE(SUM(grand_total)::float8, 0.0)
           FROM sales WHERE DATE(created_at) = CURRENT_DATE AND payment_status <> 'REFUNDED'
             AND (payment_split->>$1)::numeric > 0"#,
    )
    .bind(method.to_lowercase())
    .fetch_one(pool)
    .await?;

    let (count, total) = result;
    let count = count.unwrap_or(0);
    let total = total.unwrap_or(0.0);

    Ok(ChatResponse {
        response: format!("**Today's {} Sales:**\n• Bills: **{}**\n• Revenue: **₹{:.2}**", method.to_uppercase(), count, total),
        actions: None,
    })
}

async fn handle_product_count(pool: &sqlx::PgPool) -> Result<ChatResponse, crate::common::errors::AppError> {
    let count: (i64, i64) = sqlx::query_as(
        r#"SELECT COUNT(*), COUNT(*) FILTER (WHERE stock_quantity <= GREATEST(min_stock_level, 5))
           FROM products WHERE is_active = TRUE"#,
    )
    .fetch_one(pool)
    .await?;

    Ok(ChatResponse {
        response: format!(
            "**Product Catalog:**\n• Total active: **{}**\n• Low stock (≤5): **{}**",
            count.0, count.1
        ),
        actions: Some(vec![ActionSuggestion {
            action_type: "navigate".to_string(),
            label: "View Products".to_string(),
            params: Some(serde_json::json!({"path": "/products"})),
            dangerous: None,
        }]),
    })
}

async fn handle_open(feature: &str) -> Result<ChatResponse, crate::common::errors::AppError> {
    let f = feature.to_lowercase();
    let found = if f == "ai" {
        Some((&"/ai-assistant"[..], "AI Assistant"))
    } else {
        FEATURE_ROUTES
            .iter()
            .find(|(keywords, _, _)| keywords.iter().any(|k| f.contains(k)))
            .map(|(_, path, label)| (*path, *label))
    };

    let Some((path, label)) = found else {
        return Ok(ChatResponse {
            response: format!(
                "I couldn't find a feature for **\"{}\"**.\n\nTry: **open units**, **open products**, **go to sales**, **open inventory**, **open partners**…",
                feature
            ),
            actions: None,
        });
    };

    Ok(ChatResponse {
        response: format!("Opening the **{}** page.", label),
        actions: Some(vec![ActionSuggestion {
            action_type: "navigate".to_string(),
            label: format!("Open {label}"),
            params: Some(serde_json::json!({"path": path})),
            dangerous: None,
        }]),
    })
}

// Most specific keywords must come first so "purchase return" wins over "purchases",
// "inventory ledger" over "inventory", and so on.
const FEATURE_ROUTES: &[(&[&str], &str, &str)] = &[
    (&["purchase return", "purchase-return"], "/purchase-returns", "Purchase Returns"),
    (&["sales return", "sales-return", "customer return"], "/sales-returns", "Sales Returns"),
    (&["inventory ledger", "movement ledger", "stock ledger", "ledger"], "/inventory-ledger", "Movement Ledger"),
    (&["sync diagnostic", "diagnostics"], "/sync-diagnostics", "Sync Diagnostics"),
    (&["profit", "p&l", "profit and loss", "pl report"], "/pl", "Profit & Loss"),
    (&["ai assistant", "assistant", " ai", "ai chat"], "/ai-assistant", "AI Assistant"),
    (&["unit"], "/units", "Units"),
    (&["categor"], "/categories", "Categories"),
    (&["brand"], "/brands", "Brands"),
    (&["tax"], "/tax-config", "Tax Config"),
    (&["barcode"], "/barcodes", "Barcodes"),
    (&["register", "reconcil", "cash drawer"], "/registers", "Registers"),
    (&["batch"], "/batches", "Batch Tracker"),
    (&["expense"], "/expenses", "Expenses"),
    (&["partner", "supplier", "customer", "vendor", "client"], "/partners", "Partners"),
    (&["purchas"], "/purchases", "Purchases"),
    (&["product", "item", "catalog", "menu"], "/products", "Products"),
    (&["inventory", "stock", "warehouse"], "/inventory", "Inventory"),
    (&["pos", "billing", "counter"], "/pos", "POS Billing"),
    (&["insight", "analytic"], "/insights", "Insights"),
    (&["user"], "/users", "Users"),
    (&["backup"], "/backups", "Backups"),
    (&["audit"], "/audit", "Audit Logs"),
    (&["setting"], "/settings", "Settings"),
    (&["sale"], "/sales", "Sales"),
    (&["dashboard", "home"], "/", "Dashboard"),
];

fn help_text() -> ChatResponse {
    ChatResponse {
        response: "Here's what I can help with:\n\n\
            **Inventory:**\n\
            • \"low stock\" — products with ≤ 5 units\n\
            • \"stock of [product]\" — check stock for a specific item\n\
            • \"search [name]\" — find products\n\
            • \"product count\" — total product stats\n\
            • \"expiring\" — products expiring soon\n\n\
            **Sales:**\n\
            • \"today's sales\" — today's revenue breakdown\n\
            • \"daily summary\" — full daily overview\n\
            • \"top selling\" — best sellers last 30 days\n\
            • \"cash sales\" / \"upi sales\" — by payment method\n\n\
            **Navigation:**\n\
            • \"open units\" / \"open products\" / \"go to sales\" — jump straight to a feature\n\n\
            **Suppliers:**\n\
            • \"suppliers\" — list all active suppliers\n\n\
            **General:**\n\
            • \"help\" — this message"
            .to_string(),
        actions: None,
    }
}

fn fallback(msg: &str) -> ChatResponse {
    ChatResponse {
        response: format!(
            "I'm not sure what you mean by **\"{}\"**.\n\nTry asking about:\n• stock levels\n• today's sales\n• product search\n• supplier info\n\nType **\"help\"** to see all available commands.",
            msg
        ),
        actions: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn open_purchase_is_classified_as_open_feature() {
        match classify_intent("open purchase") {
            Intent::Open(feature) => assert_eq!(feature, "purchase"),
            other => panic!("expected Intent::Open, got {other:?}"),
        }
    }

    #[test]
    fn open_the_units_strips_article() {
        match classify_intent("open the units") {
            Intent::Open(feature) => assert_eq!(feature, "units"),
            other => panic!("expected Intent::Open, got {other:?}"),
        }
    }

    #[test]
    fn purchase_feature_maps_to_purchases_route() {
        let found = FEATURE_ROUTES
            .iter()
            .find(|(keywords, _, _)| keywords.iter().any(|k| "purchase".contains(k)))
            .expect("purchase must map to a route");
        assert_eq!(found.1, "/purchases");
    }

    #[tokio::test]
    async fn handle_open_purchase_returns_navigate_action() {
        let res = handle_open("purchase").await.unwrap();
        assert!(res.response.contains("Purchases"));
        let actions = res.actions.expect("expected an action");
        assert_eq!(actions.len(), 1);
        assert_eq!(actions[0].action_type, "navigate");
        assert_eq!(actions[0].params.as_ref().unwrap()["path"], "/purchases");
    }

    #[tokio::test]
    async fn handle_open_unknown_feature_returns_hint() {
        let res = handle_open("quantum waffle").await.unwrap();
        assert!(res.response.contains("couldn't find a feature"));
        assert!(res.actions.is_none());
    }
}
