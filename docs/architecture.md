# Architecture

## The idea

Billing must never wait for a network. So the till is a complete program with its own database, and the central server is where the tills, the stock room and the office meet.

| Part | Built with | Why |
|---|---|---|
| API | Rust, Axum, SQLx | All business rules live here once, with predictable speed on small hardware |
| Central database | PostgreSQL | Row locks and transactions keep stock and money correct with several tills |
| Desktop till | C#, WPF, SQLite | Shops run Windows; native access to printers and scanners; works offline |
| Dashboard | React, TypeScript | Opens in any browser, and inside the desktop app for managers |
| Phone app | Flutter | Camera scanning in the stock room, with its own offline queue |
| Forecasts | Python, FastAPI | Only reads data; if it stops, nothing else is affected |

## Life of an offline bill

```mermaid
sequenceDiagram
    participant C as Cashier
    participant T as Till (SQLite)
    participant S as API
    participant D as PostgreSQL
    participant O as Office screens

    C->>T: Complete sale
    T->>T: Save bill, stock and upload job in one transaction
    T-->>C: Receipt printed
    Note over T,S: Connection returns, minutes or hours later
    T->>S: POST /sync/push (event id, bill)
    S->>D: One transaction: remember event id, save bill, deduct batches, record payment
    S-->>T: This event: processed
    T->>T: Remove from upload queue
    S-->>O: SALE_CREATED over WebSocket
    Note over T,S: Sent twice? The id is known, so nothing changes.
```

Two rules make this safe:

- **Exactly once.** The event ID and its effects are saved in the same transaction. A crash in between leaves neither.
- **Never refuse the past.** A live sale is refused when stock is missing. An uploaded one has already happened, so it is stored, and problems go to the audit log: `STOCK_SHORTFALL`, `PRICE_MISMATCH`, `CREDIT_LIMIT_EXCEEDED`, `BILL_NUMBER_CLASH`, `BILL_TOTAL_MISMATCH`.

Bill numbers carry the till code and the Indian financial year, for example `P01/2627/000123`, so offline tills never need to agree on a number.

## Money and tax

- Shelf prices include GST. Tax is taken out of the price, never added on top.
- Amounts are calculated in whole paise, and `taxable + CGST + SGST` always equals the price paid.
- The same rules exist in Rust, C# and TypeScript because each till must price a bill alone. [`gst-vectors.json`](../shared/contracts/gst-vectors.json) is tested against all three.
- Profit is net revenue without GST, minus the cost stored on each sold line, minus expenses.

## Stock

- Goods arrive in batches. A sale takes from the batch that expires first and never from an expired one.
- Every change writes a ledger row with the quantity before and after.
- Cancelling or returning puts goods back into the batch they came from.

## Data model

The main tables only:

```mermaid
erDiagram
    products ||--o{ inventory_batches : "arrives in"
    products ||--o{ inventory_transactions : "ledger"
    sales ||--|{ sale_items : contains
    products ||--o{ sale_items : "sold as"
    sales ||--o{ payments : "paid by"
    sales ||--o{ returns : "may have"
    returns ||--|{ return_items : contains
    customers ||--o{ sales : buys
    customers ||--o{ customer_transactions : "credit ledger"
    suppliers ||--o{ purchases : supplies
    purchases ||--|{ purchase_items : contains
    register_sessions ||--o{ sales : "cash drawer shift"
    users ||--o{ sales : bills
    roles ||--o{ role_permissions : grants
    permissions ||--o{ role_permissions : ""
```

The schema is in [`services/rust_api/schema`](../services/rust_api/schema). The API applies missing files at startup, one server at a time.

## Security

- Passwords are hashed with Argon2id. Access tokens expire; signing out ends the refresh token on the server.
- Each request is checked against the user's current permissions. A route without a rule is denied.
- The server decides price, cashier and refund. Values sent by a client are compared, not trusted.
- The API writes sensitive actions to `audit_logs`.

## Known limits

- One shop per installation. The tables have a store column, but the screens do not switch between shops.
- The desktop till stores its product list and bills in an unencrypted SQLite file, so protect the Windows account.
- The "AI" page matches questions to fixed database queries. It does not use a language model.
