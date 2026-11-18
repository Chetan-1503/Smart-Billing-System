# S-Mart — Final Production Architecture

## 1. Core Decision

| Layer | Technology |
|---|---|
| Primary database | PostgreSQL |
| Backend | Rust + Axum + Tokio |
| Windows billing application | C# + .NET + WPF |
| Mobile application | Flutter + Dart |
| Web administration | React + TypeScript |
| Local/offline database | SQLite |
| Real-time communication | WebSocket |
| Cache / event infrastructure | Redis — declared in docker-compose, optional (not required by the API today) |
| Analytics | Rust `analytics` module — velocity classification + reorder suggestions over the `v_fact_sales` mart |

## 2. Overall Architecture

```text
                         ┌──────────────────────┐
                         │    PostgreSQL DB     │
                         │   SOURCE OF TRUTH    │
                         └──────────┬───────────┘
                                    │
                             Rust API Server
                              Axum + Tokio
                                    │
                ┌───────────────────┼───────────────────┐
                │                   │                   │
                ▼                   ▼                   ▼
        ┌──────────────┐    ┌──────────────┐    ┌──────────────┐
        │ Windows POS  │    │ Flutter App  │    │ React Admin  │
        │ C# + WPF     │    │   Android    │    │ Web Dashboard│
        └──────┬───────┘    └──────────────┘    └──────────────┘
               │
            SQLite
        Offline Storage
               │
               ▼
          Sync Engine
               │
               ▼
          Rust Backend
```

### Real-Time Updates

```text
POS #1
  │
  ▼
Rust API
  │
  ▼
PostgreSQL
  │
  ▼
Event
  │
  ▼
WebSocket
 ├────────► POS #2
 ├────────► POS #3
 ├────────► Flutter
 └────────► React Dashboard
```

## 3. Why PostgreSQL Is the Main Database

PostgreSQL is the single source of truth. Every important business transaction ultimately exists in PostgreSQL.

```text
Product      Supplier
    ↓            ↓
Inventory    Purchase
    ↓            ↓
Sale         Purchase Items
    ↓            ↓
Sale Items   Inventory
    ↓
Payment
```

This gives consistent relationships and transactional integrity.

## 4. Why SQLite Is Not the Main Database

SQLite is extremely fast locally, lightweight, easy to deploy, and excellent for offline/single-device use. But the system has POS #1–#3, Mobile, Admin Dashboard, and a Server that all need to work with the same business data.

Therefore:

- **PostgreSQL** = central database
- **SQLite** = local/offline database

## 5. Live Data

Example: inventory contains Coke 500ml = 20. POS #1 sells 3.

```text
POS #1 → Rust API → PostgreSQL → Stock becomes 17
```

The backend publishes `STOCK_UPDATED`, and connected clients receive it via WebSocket:

```text
POS #2 → 17    POS #3 → 17    Mobile → 17    Dashboard → 17
```

No full-app refresh needed.

## 6. WebSocket Real-Time Layer

REST API is used for normal operations (`GET`, `POST`, `PUT`, `PATCH`, `DELETE`). WebSocket is used for live events.

Event types: `PRODUCT_UPDATED`, `STOCK_UPDATED`, `SALE_CREATED`, `PURCHASE_CREATED`, `RETURN_CREATED`, `PAYMENT_RECEIVED`, `USER_STATUS_CHANGED`.

```json
{
    "event": "STOCK_UPDATED",
    "product_id": "P10045",
    "new_stock": 17
}
```

The client updates its screen immediately.

## 7. Rust Backend

Rust is the central business layer.

```text
Rust
 ├── Axum
 ├── Tokio
 ├── SQLx
 ├── Serde
 ├── JSON Web Tokens
 └── WebSocket
```

**SQLx** is used rather than a full ORM — it gives strong compile-time SQL checking while retaining direct SQL control.

### Backend Responsibilities

- **Authentication**: `/login`, `/refresh`, `/logout`
- **Products**: `/products`, `/products/{id}`, `/products/barcode/{barcode}`
- **Inventory**: `/inventory`, `/inventory/{product_id}`, `/inventory/adjust`
- **Billing**: `/sales`, `/sales/{id}`, `/sales/{id}/cancel`
- **Purchases**: `/purchases`, `/purchases/{id}`, `/purchases/receive`
- **Suppliers**: `/suppliers`
- **Customers**: `/customers`
- **Returns**: `/returns`
- **Reports**: `/reports/sales`, `/reports/inventory`, `/reports/profit`
- **Synchronization**: `/sync/push`, `/sync/pull`, `/sync/status`

### Module Structure

```text
src/
├── main.rs               # App startup, router assembly
├── config/               # Environment config, AppState
├── database/             # PgPool setup
├── middleware/           # JWT auth guard
├── common/               # Error types, API response wrapper
├── auth/                 # Login, refresh, JWT service
├── users/                # User CRUD
├── products/             # Product CRUD, barcode lookup
├── inventory/            # Stock, adjustments, ledger
├── billing/              # Sales, invoices
├── payments/             # Payment processing
├── purchases/            # Purchase orders
├── suppliers/            # Supplier management
├── customers/            # Customer management
├── returns/              # Return processing
├── reports/              # Reporting endpoints
├── sync/                 # Sync engine
└── audit/                # Audit log service
```

## 8. PostgreSQL Database Structure

```text
users, roles, permissions, user_roles
stores, terminals
products, product_barcodes, categories, brands, units
inventory, inventory_transactions, stock_adjustments
sales, sale_items, payments
purchases, purchase_items
suppliers, supplier_payments
customers, customer_transactions
returns, return_items
expenses
taxes, discounts
audit_logs, sync_logs
```

## 9. Product Database

```text
products
--------
id, sku, name, description, category_id, brand_id, unit_id,
hsn_code, gst_rate, purchase_price, mrp, selling_price,
minimum_stock, maximum_stock, is_active, created_at, updated_at

product_barcodes
----------------
id, product_id, barcode, barcode_type, is_primary
```

One product may have multiple barcodes.

## 10. Inventory Design

Instead of blindly modifying `stock = 50`, maintain an inventory ledger.

```text
Opening Stock       +100
Purchase             +50
Sale                 -20
Customer Return       +2
Damage                -3
Adjustment             -1
-------------------------
Current Stock        128
```

Tables: `inventory`, `inventory_transactions`, `stock_adjustments`. This gives full traceability.

## 11. Critical Billing Transaction

A sale must be atomic.

```text
BEGIN TRANSACTION
  Create sale
  Create sale items
  Reduce inventory
  Create payment
  Create inventory transaction
  Create audit record
COMMIT
```

If anything fails → `ROLLBACK`. Prevents situations like "payment recorded but stock wasn't reduced".

## 12. POS Application (C# + .NET + WPF)

WPF is chosen because the environment is primarily Windows with hardware such as barcode scanners, thermal/label printers, cash drawers, USB devices, network printers, and touchscreens.

### POS Architecture

```text
SMart.POS
│
├── Presentation
├── Application
├── Domain
├── Infrastructure
├── Hardware        → BarcodeScanner, ReceiptPrinter, LabelPrinter, CashDrawer, CustomerDisplay
├── LocalDatabase
├── Synchronization
└── Networking
```

The hardware layer makes replacing peripherals easier.

## 13. POS Billing Flow

Normal online operation:

```text
Scan Barcode → C# POS → Rust API → PostgreSQL → Product information → Cart
→ Payment → Sale transaction → PostgreSQL → Receipt
```

The POS keeps a local product/barcode index cache so barcode lookup stays fast without depending on a remote round trip per scan.

## 14. Local SQLite

SQLite stores: cached products, cached barcodes, pending sales, pending payments, pending inventory transactions, sync queue, POS configuration, and temporary data.

```text
Network failure → POS switches to offline mode → SQLite → Billing continues
```

## 15. Offline Synchronization

Server goes down at 7:00 PM; cashier keeps billing.

```text
SALE-001 → PENDING    SALE-002 → PENDING    SALE-003 → PENDING
```

At 7:15 PM the server returns; the sync engine sends them:

```text
SQLite → Sync Queue → Rust API → PostgreSQL → ACK → SYNCED
```

## 16. Avoiding Duplicate Bills

Every transaction gets a globally unique UUID, stored with a unique constraint.

```text
Request #1 → accepted
Request #2 → already processed (no duplicate sale)
```

Idempotency is essential for offline synchronization.

## 17. Multiple POS Counters

POS #1–#4 all connect to `Rust API → PostgreSQL`. There is no central database per POS; each POS keeps only its local SQLite database for caching/offline work.

## 18. Stock Concurrency

Stock = 10. Nearly simultaneously: POS 1 sells 6, POS 2 sells 5. The server must prevent over-selling 11 units.

```sql
UPDATE inventory
SET quantity = quantity - 1
WHERE product_id = $1
AND quantity >= 1;
```

Check the affected row count. If zero → insufficient stock. This is safer than client-side stock calculations. PostgreSQL transactions + row-level locking handle this correctly.

## 19. Redis

Redis is not the database. It is used selectively for: session/cache, rate limiting, short-lived data, distributed event/pub-sub, and frequently requested data. PostgreSQL remains authoritative.

## 20. Flutter Mobile Application

Features: login, dashboard, barcode scanner, product search, stock checking, physical stock, stock adjustment, purchase receiving, low stock, product details.

```text
Flutter → Rust API → PostgreSQL
```

The mobile app never talks to PostgreSQL directly.

## 21. React Admin Dashboard

Audience: owner, manager, administrator, accountant.

- **Dashboard**: today's sales, today's profit, transactions, low stock, top products, purchases, expenses, outstanding payments
- **Reports**: daily, weekly, monthly, yearly, product-wise, category-wise, cashier-wise, terminal-wise

## 22. Analytics

Analytics is outside the critical billing path and never blocks it.

```text
Billing stays: C# → Rust → PostgreSQL
```

The Rust `analytics` module derives velocity classification (FAST / MEDIUM /
SLOW / DEAD) and reorder suggestions from the `v_fact_sales` mart, exposed at
`/analytics/velocity` and `/analytics/reorder`. React admin insights panels
consume those endpoints directly; the API stays the single data boundary.

```text
Sales → v_fact_sales mart → /analytics/velocity, /analytics/reorder → Insights panels
```

## 23. Security

- **Authentication**: JWT access token + refresh token
- **Authorization**: RBAC roles — `OWNER`, `ADMIN`, `MANAGER`, `CASHIER`, `INVENTORY_MANAGER`, `ACCOUNTANT`
- **Passwords**: never stored in plain text; modern hashing like Argon2id
- **Database**: PostgreSQL is never directly exposed to client devices. Clients talk to the Rust API, which talks to PostgreSQL.

## 24. Audit System

Every sensitive operation is recorded, e.g.:

```text
User:   cashier01
Action: DISCOUNT_CHANGED
Invoice: INV-2026-001234
Old:    ₹100
New:    ₹80
Time:   18:32:14
```

Also tracked: price changes, stock adjustments, invoice cancellation, returns, discounts, user changes, permission changes.

## 25. Backup Strategy

- Daily full backup
- Continuous WAL archiving
- Periodic restore testing

A backup that has never been restored/tested is not a reliable backup strategy.

## 26. Network Architecture for the Shop

Local installation:

```text
                Router / LAN
                     │
             ┌───────┴───────┐
             │               │
        Server PC         Wi-Fi AP
             │               │
       PostgreSQL        ┌────┼────┐
       Rust API          │    │    │
                        POS  Mobile Admin
```

Billing doesn't need an external cloud service to operate inside the shop.

## 27. If Internet Goes Down

- **Local LAN still working**: `POS → Local Rust Server → PostgreSQL` — billing continues normally.
- **Entire local server/network fails**: POS falls back to `POS → SQLite` and synchronizes when connectivity returns.

Two levels of resilience.

## 28. Performance Strategy

Optimize the architecture rather than chasing random "fast" technologies.

- **Barcode lookup**: local cache/index (`Barcode → SQLite/index → milliseconds`)
- **Online transaction**: `POS → Rust → PostgreSQL`
- **Live update**: `PostgreSQL transaction → Event → WebSocket → Clients`
- **Database**: proper indexes, transactions, connection pooling, prepared queries, query optimization, pagination, proper schema design

## 29. Database Indexing

Critical indexes:

```text
products.sku
product_barcodes.barcode
sales.invoice_number
sales.created_at
inventory.product_id
sale_items.product_id
purchases.created_at
inventory_transactions.created_at
```

Barcode lookup must have a proper index — never scan millions of product records to find `8901234567890`.

## 30. Database Connection Pool

Rust never creates a new PostgreSQL connection per request. A pool of reused connections is used:

```text
Rust API → Connection 1, 2, 3, 4, ...
```

This improves throughput and latency.

## 31. Real-Time Event Architecture

Event types: `SALE_CREATED`, `STOCK_UPDATED`, `PRODUCT_UPDATED`, `PURCHASE_RECEIVED`, `RETURN_CREATED`, `PAYMENT_RECEIVED`.

A sale can produce multiple events:

```text
SALE_CREATED + STOCK_UPDATED + PAYMENT_RECEIVED
```

Clients subscribed to the relevant events update their UI.

## 32. Data Consistency Rule

The client does not decide the final stock. The server/database does.

```text
Mobile → "Add 10 stock" → Rust API → PostgreSQL transaction → New authoritative stock → Event → All clients
```

This prevents conflicting data.

## 33. Main Modules

1. Authentication
2. User Management
3. Role Management
4. Product Management
5. Category Management
6. Brand Management
7. Barcode Management
8. Inventory
9. POS Billing
10. Payments
11. Customers
12. Suppliers
13. Purchases
14. Returns
15. Expenses
16. Discounts
17. Taxes/GST
18. Reports
19. Analytics
20. Notifications
21. Audit Logs
22. Synchronization
23. Backup/Restore
24. System Settings

## 34. Development Phases

1. **Phase 1 — Database**: PostgreSQL schema, indexes, constraints, transactions, seed data
2. **Phase 2 — Rust Backend**: authentication, products, barcode, inventory, sales, payments
3. **Phase 3 — Windows POS**: login, product search, barcode scanning, cart, billing, payment, receipt printing
4. **Phase 4 — Real-Time**: WebSocket, events, stock updates, multi-POS synchronization
5. **Phase 5 — Offline**: SQLite, sync queue, conflict handling, idempotency, recovery
6. **Phase 6 — Inventory/Purchases**: suppliers, purchases, stock receiving, returns, adjustments
7. **Phase 7 — Mobile**: Flutter barcode, inventory, stock counting
8. **Phase 8 — Admin**: React dashboard, reports, management
9. **Phase 9 — Analytics**: `v_fact_sales` mart, velocity classification, reorder suggestions (Rust `analytics` module)
10. **Phase 10 — Production Hardening**: security, backups, monitoring, logging, performance testing, failure testing, recovery testing

## 35. Final Technology Decision

```text
┌──────────────────────────────────────────────┐
│              S-MART ERP / POS               │
├──────────────────────────────────────────────┤
│ Windows POS       → C# + .NET + WPF         │
│ Mobile            → Flutter + Dart           │
│ Admin Web         → React + TypeScript       │
│ Backend           → Rust + Axum + Tokio      │
│ Primary DB        → PostgreSQL               │
│ Offline DB        → SQLite                   │
│ Real-time         → WebSocket                │
│ Cache/Events      → Redis (optional)           │
│ Analytics         → Rust + v_fact_sales mart     │
│ API Format        → REST + JSON              │
│ API Documentation → OpenAPI                  │
│ Version Control   → Git + GitHub             │
└──────────────────────────────────────────────┘
```

### The Most Important Architectural Rule

- **PostgreSQL** is the source of truth.
- **Rust** is the business/API layer.
- **WebSocket** provides live updates.
- **C# WPF** is the primary Windows POS.
- **Flutter** is the mobile application.
- **SQLite** is only the local/offline safety layer.
- **React** is the management interface.
- **Analytics** is outside the critical billing path; velocity/reorder come from the Rust `analytics` module and the `v_fact_sales` mart.
