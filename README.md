# S-Mart — Enterprise Retail ERP + POS System

Offline-first retail operating system for local marts, supermarkets, wholesale stores, and multi-counter billing environments.

## Technology Stack

| Layer | Technology | Purpose |
|---|---|---|
| 🖥️ POS / Desktop Shell | C# + .NET 9 + WPF (+ WebView2) | Unified desktop app: role-routed login → native billing and/or embedded ERP dashboard |
| 📱 Mobile App | Flutter + Dart | Inventory, barcode scanning, stock ops |
| ⚡ Backend | Rust + Axum + Tokio | High-performance REST API with enforced RBAC |
| 🗄️ Main Database | PostgreSQL 18 | Central transactional database |
| 💾 Local POS Database | SQLite | Offline billing/cache |
| ⚡ Cache | Redis 7 | Fast cache, sessions, temporary data |
| 📊 Analytics/ML | Python | Forecasting, analytics, recommendations |
| 🌐 Admin Dashboard | React + TypeScript | Management dashboard (embedded in WPF shell for admins) |
| 🔐 Authentication | JWT + Refresh Tokens + RBAC | Secure access control |

## What's Implemented

### Backend (Rust API — `services/rust_api`)
- **JWT auth** with refresh tokens; every route except `/health`, `/auth/login`, `/auth/refresh` requires a valid token.
- **Global RBAC middleware** (`middleware/rbac.rs`): static route→permission map, per-user effective permission cache (60 s TTL), grant/deny user overrides (`user_permissions`), OWNER/ADMIN bypass. Verified matrix: e.g. CASHIER can bill and view stock but gets 403 on users/profit/expenses.
- **Core ERP**: products, inventory adjustments, suppliers, purchases, customers + ledger, returns (restock + customer ledger refund).
- **Stock ledger integrity**: every movement writes `inventory_transactions` (sales, cancels, offline sync, returns, counts).
- **Expenses module**: CRUD + per-category summaries, audit-logged, `EXPENSE_MANAGE` permission (ACCOUNTANT/MANAGER roles included).
- **Stock-count sessions**: snapshot → tally → complete applies variances atomically with `STOCK_COUNT` ledger rows + audit trail.
- **Product history endpoint**: per-product stock-movement ledger + sales timeline.
- **Reports**: daily sales, inventory valuation, monthly P/L (`gross_profit`, `operating_expenses`, `net_profit`).
- **Audit logs** for all privileged actions; realtime WebSocket events (stock/product updates).

### Desktop App (WPF — `apps/pos_wpf`)
- **Single-app role routing**: OWNER/ADMIN/MANAGER/ACCOUNTANT/INVENTORY_MANAGER get a shell with tabs for native **POS Billing** and an **embedded Admin Dashboard** (WebView2 → `SMART_DASHBOARD_URL`, default `http://localhost:4173`); cashiers land directly in billing.
- Dark/light theme + accent presets persisted locally; keyboard-wedge barcode scanner; receipt overlay printing.

### Admin Dashboard (`apps/admin_react`)
- Sales, products, inventory (**stock levels + stock counts**), purchases, partners (suppliers/customers), **expenses**, insights, audit logs, users (admin-only).
- Monthly profit chart plots gross vs net; dark/light mode + accent picker persisted in localStorage.

## Repository Layout

```
smart_billing/
├── apps/
│   ├── pos_wpf/              # C# WPF desktop shell + POS billing (.NET 9)
│   ├── smart_mobile/         # Flutter mobile app (inventory/scanning)
│   └── admin_react/          # React + TypeScript admin dashboard
├── services/
│   ├── rust_api/             # Rust + Axum backend API
│   │   ├── schema/           # Migrations 001–014 (apply in order)
│   │   └── src/
│   └── analytics/            # Analytics service (Python FastAPI, :8100)
├── shared/
│   └── contracts/            # Cross-service payload schemas
├── infra/                    # Docker + infrastructure configs
└── docs/                     # Architecture documentation
```

## Architecture

```text
        WINDOWS DESKTOP (one app)
    WPF shell ─ native BillingView
        └─ WebView2 ⇄ React Admin UI
                    │
Flutter mobile ──┘
                 │
                 ▼
          RUST + AXUM API  (JWT + RBAC on every route)
                 │
     ┌───────────┼─────────────┐
     ▼           ▼             ▼
 PostgreSQL   Redis*      Sync Engine (SQLite ↔ PG)
     │
     ▼
 Analytics — Rust velocity/reorder (in rust_api :8000) + Python ML service (:8100)
```

*Redis ships in `infra/docker-compose.yml` for optional use; the API does not depend on it today.

## Running Locally

1. **Database**: PostgreSQL 18 at `127.0.0.1`, database `smart_billing`. Apply migrations in order:
   ```
   psql -U postgres -d smart_billing -f services/rust_api/schema/00N_*.sql   (001…014)
   ```
2. **API**: `cargo run` in `services/rust_api` (listens on :8000).
3. **Admin UI**: `npm run build && npm run preview -- --port 4173` in `apps/admin_react`.
4. **Desktop**: launch `apps/pos_wpf/src/SMart.POS` (debug build). Set `SMART_DASHBOARD_URL` to override the embedded dashboard address.

Default seeded login: `admin` / `admin123` (change in production).

## Core Principles

- Billing must stay local, fast, and offline-capable.
- Analytics must never block billing.
- Writes sync in the background.
- Local infrastructure is the default operating mode.
- Security: RBAC on every route, audit logging, JWT authentication.

## Development Status

1. ✅ **Foundation** — PostgreSQL schema + Rust API + Authentication + enforced RBAC
2. ✅ **POS** — C# WPF + SQLite + barcode scanner + billing + receipt printing
3. ✅ **Synchronization** — SQLite ↔ Rust ↔ PostgreSQL (ledger-complete, mobile JWT auth)
4. ✅ **Inventory** — Products, stock, purchases, suppliers, returns, expenses, stock counts, product history
5. ✅ **Admin Dashboard** — P/L breakdown, CSV exports, reorder alerts, backups/restore screen
6. ✅ **Reliability** — SSO token handoff to embedded dashboard (WebView2), pg_dump/pg_restore backup module (`BACKUP_RESTORE` permission)
7. ✅ **Analytics** — `v_fact_sales` mart, velocity classification + reorder suggestion endpoints, live Insights panels (`services/analytics` :8100)
