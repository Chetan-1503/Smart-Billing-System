# S-Mart — Enterprise Retail ERP + POS System

Offline-first retail operating system for local marts, supermarkets, wholesale stores, and multi-counter billing environments.

## Technology Stack

| Layer | Technology | Purpose |
|---|---|---|
| 🖥️ POS Billing | C# + .NET 9 + WPF | Main Windows billing application |
| 📱 Mobile App | Flutter + Dart | Inventory, barcode scanning, stock ops |
| ⚡ Backend | Rust + Axum + Tokio | High-performance REST API |
| 🗄️ Main Database | PostgreSQL 16 | Central transactional database |
| 💾 Local POS Database | SQLite | Offline billing/cache |
| ⚡ Cache | Redis 7 | Fast cache, sessions, temporary data |
| 📊 Analytics/ML | Python | Forecasting, analytics, recommendations |
| 🌐 Admin Dashboard | React + TypeScript | Management dashboard |
| 🔐 Authentication | JWT + Refresh Tokens + RBAC | Secure access control |

## Repository Layout

```
smart_billing/
├── apps/
│   ├── pos_wpf/              # C# WPF POS billing application (.NET 9)
│   ├── mobile_flutter/       # Flutter mobile app (inventory/scanning)
│   └── admin_react/          # React + TypeScript admin dashboard
├── services/
│   ├── rust_api/             # Rust + Axum backend API
│   └── python_analytics/     # Python forecasting & BI service
├── shared/
│   └── contracts/            # Cross-service payload schemas
├── infra/                    # Docker + infrastructure configs
└── docs/                     # Architecture documentation
```

## Architecture

```text
                         S-MART ERP / POS
                              │
       ┌──────────────────────┼──────────────────────┐
       │                      │                      │
       ▼                      ▼                      ▼
   WINDOWS POS           MOBILE APP            WEB ADMIN
   C# + WPF               Flutter              React + TS
       │                      │                      │
    SQLite                  API                    API
       │                      │                      │
       └──────────────────────┼──────────────────────┘
                              │
                              ▼
                       RUST + AXUM API
                              │
             ┌────────────────┼────────────────┐
             │                │                │
             ▼                ▼                ▼
        PostgreSQL          Redis          Sync Engine
             │
             ▼
       Python Analytics
             │
             ▼
       ML Forecasting
```

## Core Principles

- Billing must stay local, fast, and offline-capable.
- Analytics must never block billing.
- Writes sync in the background.
- Local infrastructure is the default operating mode.
- Security: RBAC, audit logging, JWT authentication.

## Development Phases

1. **Foundation** — PostgreSQL schema + Rust API + Authentication
2. **POS** — C# WPF + SQLite + barcode scanner + billing + receipt printing
3. **Synchronization** — SQLite ↔ Rust ↔ PostgreSQL
4. **Inventory** — Products, stock, purchases, suppliers, returns
5. **Mobile** — Flutter login, barcode scanner, inventory, stock adjustment
6. **Admin Dashboard** — React admin panel, reports, management
7. **Analytics** — Python sales analysis, ML forecasting, recommendations
