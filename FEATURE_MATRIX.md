# Smart Billing — Feature Matrix

Feature coverage across the four clients (WPF POS, React admin, Flutter mobile, Rust backend).
Status legend: ✅ shipped & verified · 🔶 partial · ⛔ not exposed in this client.

| # | Feature | Backend (Rust module / endpoints) | React Admin | WPF POS | Flutter Mobile |
|---|---------|----------------------------------|-------------|---------|----------------|
| 1 | Auth & RBAC (JWT + refresh + logout + me) | `auth` — `/auth/login`, `/auth/refresh`, `/auth/logout`, `/auth/me`; `middleware/rbac` per-route permissions | `LoginPage` | Login + SSO token handoff to embedded dashboard (WebView2) | `login_screen`, `mobile_auth` |
| 2 | Users & roles | `users` — `/users`, `/users/{id}` | `UsersPage` | admin-only (role-routed) | ⛔ |
| 3 | Products (incl. weighted items: `is_weighted`, `quantity_precision`) & product history | `products` — `/products`, `/products/{id}`, `/products/{id}/history`, `/products/barcode/{barcode}`, `/products/barcodes` | `ProductsPage` (weighted form + badge) | 🔶 via catalog | `products_screen`, `product_detail_screen` (isWeighted/quantityPrecision) |
| 4 | Barcode management (multi-barcode, primary, print) | `barcodes` — `/products/{id}/barcodes`, `/barcodes/{barcode_id}` | `BarcodeManagePage` | Barcode scanner (POS) | `scan_barcode_sheet` |
| 5 | Master data: categories / brands / units / taxes | `master_data` — `/categories`, `/brands`, `/units`, `/taxes` | `CategoriesPage`, `BrandsPage`, `UnitsPage`, `TaxConfigPage` | 🔶 | ⛔ |
| 6 | Inventory stock & adjustments | `inventory` — `/inventory`, `/inventory/{product_id}`, `/inventory/adjust` | `InventoryPage` | 🔶 local stock | `inventory_screen` |
| 7 | Stock-count sessions (snapshot → tally → complete, atomic variances + audit) | `inventory/counts` — `/inventory/counts`, `/{id}`, `/{id}/items/{item_id}`, `/complete`, `/cancel` | 🔶 counted via InventoryPage | ⛔ | `stock_audit_screen` |
| 8 | Purchases & receiving (batch lanes) | `purchases` — `/purchases`, `/purchases/{id}`, `/purchases/{id}/receive` | `PurchasesPage` | ⛔ | `purchases_screen`, warehouse task lane sync |
| 9 | Purchase returns | `purchase_returns` — `/purchase-returns`, `/purchase-returns/{id}` | `PurchaseReturnPage` | ⛔ | ⛔ |
| 10 | Customers & partner ledgers (balance, credit limit, transactions) | `customers` — `/customers`, `/customers/{id}`, `/customers/{id}/transactions` | `PartnersPage` (balance/credit columns) | 🔶 | ⛔ |
| 11 | Customer payments & balance adjustments | `customers` — `/customers/{id}/payments`, `/customers/{id}/adjustments` | `PartnersPage` (Collect Payment / Adjust Balance modals) | ⛔ | ⛔ |
| 12 | Suppliers (incl. payments) | `suppliers` — `/suppliers`, `/suppliers/{id}`, `/suppliers/{id}/payments` | `PartnersPage` (supplier tab) | ⛔ | ⛔ |
| 13 | Billing / sales & cancellations | `billing` — `/sales`, `/sales/{id}`, `/sales/{id}/cancel` | `PosPage`, `SalesPage` | ✅ native billing (SQLite, offline) | ⛔ (read via history) |
| 14 | Sale payments & multi-payment | `payments` — `/payments`, `/payments/{id}`, `/payments/sale/{sale_id}` | `SalesPage` detail | ✅ | ⛔ |
| 15 | Returns (sales) | `returns` — `/returns`, `/returns/{id}` | `SalesReturnPage` | 🔶 | ⛔ |
| 16 | Expenses | `expenses` — `/expenses`, `/expenses/summary`, `/expenses/{id}` | `ExpensesPage` | ⛔ | ⛔ |
| 17 | Register sessions (open / close / reconcile, expected-cash breakdown) | `registers` — `/registers`, `/registers/{id}`, `/registers/{id}/cash-movements`, `/registers/{id}/close`, `/registers/{id}/reconcile` | `RegistersPage` | 🔶 shift open/close | ⛔ |
| 18 | Reports: sales / inventory / expiry / profit | `reports` — `/reports/sales`, `/reports/inventory`, `/reports/expiry`, `/reports/profit` | `DashboardPage`, `PLPage` | 🔶 via dashboard | `dashboard_screen` |
| 19 | Movement ledger (`/reports/ledger`) | `reports` — `/reports/ledger` | `InventoryLedgerPage` | ⛔ | 🔶 sync worker applies ledger rows |
| 20 | Batch / lot tracking + expiry alerts (`/reports/batches`) | `reports` — `/reports/batches` | `BatchesPage` (expiry alert badge) | ⛔ | `expiry_tracker_screen` |
| 21 | Analytics & reorder suggestions (velocity classification) | `analytics` — `/analytics/velocity`, `/analytics/reorder`; `v_fact_sales` mart | `InsightsPage` | ⛔ | ⛔ |
| 22 | Synchronization (SQLite ↔ Rust ↔ PostgreSQL, event log) | `sync` — `/sync/push`, `/sync/pull`, `/sync/status`, `/sync/events`, `/sync/events/{id}/retry` | `SyncDiagnosticsPage` (status + retry) | ✅ background sync | `warehouse_sync_worker`, `sync_diagnostics_screen`, `warehouse_store` (skipped_duplicates → success) |
| 23 | Backups: create / list / restore / verify (pg_dump/pg_restore) | `admin` — `/admin/backups`, `/{filename}/restore`, `/{filename}/verify` | `BackupsPage` (Verify → SHA-256 + status modal) | 🔶 menu entry | ⛔ |
| 24 | Audit log | `audit` — `/audit`, `/audit/entity/{entity_type}` | `AuditPage` | ⛔ | ⛔ |
| 25 | AI assistant (#chat) | `ai` — `/ai/chat` | `AIAssistantPage` | ⛔ | ⛔ |
| 26 | Health check | `main` — `/health` | 🔶 (ops) | ⛔ | 🔶 (diagnostics) |
| 27 | Realtime WebSocket | `realtime` — `/ws` | 🔶 | ⛔ | ⛔ |
| 28 | Settings (client-side) | n/a | `SettingsPage` | 🔶 | 🔶 |

Clients: React admin = `apps/admin_react` (27 pages) · WPF POS = `apps/pos_wpf/src/SMart.POS` (SQLite + WebView2 dashboard + SSO) · Flutter = `apps/smart_mobile` (core + `warehouse/` module).

Cross-cutting: legacy money columns are `DOUBLE PRECISION` (migration 007 converted the original `NUMERIC` columns); money columns added in migration 014 (`register_sessions`, `cash_movements`, `supplier_transactions`, `customers.balance/credit_limit`) are exact `NUMERIC(14,2)/(12,2)`, with the API casting `::float8` at the JSON boundary. Quantities are `DOUBLE PRECISION` to support weighted (kg) items. Unless stated otherwise, every row is ✅ on all tiers after the production-hardening pass except rows explicitly marked 🔶/⛔. See `README.md` → Development Status and `PROJECT_OVERVIEW.txt` for details.