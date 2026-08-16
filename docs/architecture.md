# S-Mart — System Architecture

## Overall Architecture

```text
                         ┌─────────────────────┐
                         │    ADMIN / OWNER    │
                         │ React + TypeScript  │
                         └──────────┬──────────┘
                                    │
                                    │ REST API
                                    ▼
┌─────────────────┐        ┌─────────────────────┐
│ Flutter Mobile  │───────►│                     │
│ Inventory App   │        │    RUST BACKEND     │
└─────────────────┘        │                     │
                           │ Axum + Tokio         │
┌─────────────────┐        │ REST API             │
│ Windows POS #1  │───────►│ Authentication       │
│ C# + WPF        │        │ Business Logic       │
└─────────────────┘        │ Validation           │
                           │ Sync Engine           │
┌─────────────────┐        │                     │
│ Windows POS #2  │───────►│                     │
│ C# + WPF        │        └──────────┬──────────┘
└─────────────────┘                   │
                                      │
                         ┌────────────▼────────────┐
                         │      PostgreSQL         │
                         │    CENTRAL DATABASE     │
                         └────────────┬────────────┘
                                      │
                         ┌────────────▼────────────┐
                         │       Analytics         │
                         │ Python + ML             │
                         └─────────────────────────┘
```

## Billing Data Flow

```text
Scanner
   ↓
C# WPF
   ↓
SQLite (local)
   ↓
Product Found
   ↓
Cart
   ↓
Calculate: Qty × Price − Discount + GST = Total
   ↓
Payment (Cash / UPI / Card / Mixed)
   ↓
SQLite Transaction
   ↓
Print Receipt
   ↓
Sync Queue
   ↓
Rust API
   ↓
PostgreSQL
```

## Offline-First Strategy

```text
Normal mode:
  POS → SQLite → Rust API → PostgreSQL

Offline mode:
  POS → SQLite → BILL CREATED → RECEIPT PRINTED

When back online:
  SQLite → Sync Engine → Rust API → PostgreSQL
```

## Rust API Module Structure

```text
src/
├── main.rs               # App startup, router assembly
├── config/               # Environment config, AppState
├── database/             # PgPool setup
├── middleware/            # JWT auth guard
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

## Database Tables (PostgreSQL)

### Identity & Access
- `users`, `roles`, `permissions`, `role_permissions`

### Product Catalog
- `products`, `product_barcodes`, `categories`, `brands`, `units`

### Sales & Billing
- `sales`, `sale_items`

### Inventory
- `inventory_transactions`, `inventory_batches`, `inventory_adjustments`

### Purchases
- `purchases`, `purchase_items`

### Returns
- `returns`, `return_items`

### Commercial
- `suppliers`, `customers`, `expenses`

### Tax & Discounts
- `taxes`, `discounts`

### Infrastructure
- `stores`, `terminals`, `sync_events`, `sync_logs`, `audit_logs`

## Security & RBAC

| Role | Bill | Cancel | Price | Stock | Profit | Users |
|---|---|---|---|---|---|---|
| OWNER | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| ADMIN | ✅ | ✅ | ✅ | ✅ | ✅ | ❌ |
| MANAGER | ✅ | ✅ | ✅ | ✅ | ✅ | ❌ |
| CASHIER | ✅ | ❌ | ❌ | ❌ | ❌ | ❌ |
| INVENTORY_MANAGER | ❌ | ❌ | ❌ | ✅ | ❌ | ❌ |
| ACCOUNTANT | ❌ | ❌ | ❌ | ❌ | ✅ | ❌ |

## Development Phases

### Phase 1 — Foundation ← CURRENT
- PostgreSQL full schema
- Rust modular API + authentication + RBAC
- Database architecture

### Phase 2 — POS
- C# WPF application
- SQLite local database
- Barcode scanner integration
- Billing workflow
- Receipt printing

### Phase 3 — Synchronization
- SQLite ↔ Rust ↔ PostgreSQL sync
- Deduplication
- Conflict resolution

### Phase 4 — Inventory
- Product management
- Stock operations
- Purchase management
- Supplier management
- Returns

### Phase 5 — Flutter Mobile
- Mobile login
- Barcode scanner
- Inventory operations
- Stock adjustment
- Product lookup

### Phase 6 — React Admin
- Admin dashboard
- Reports
- Management console

### Phase 7 — Analytics
- Python sales analysis
- ML demand forecasting
- Replenishment recommendations
