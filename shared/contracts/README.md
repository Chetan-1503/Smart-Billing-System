# Shared Contracts

Machine-readable request/response contracts for the S-Mart ERP APIs.
Each file documents one domain in JSON Schema form, with `description`
fields covering endpoint paths and invariants.

## Conventions

- **Envelope**: every handler returns `ApiResponse<T>` — see
  `common.api-response.json`.
- **Money**: legacy money columns are `DOUBLE PRECISION`
  (schema 007); **new** money fields added during hardening
  (`registers`, `cash_movements`, `supplier_transactions`,
  `customers.balance`, `purchase_returns`, `sync` diagnostics) are
  `NUMERIC(14,2)` and exposed to the API as numbers (f64 JSON). The wire
  format is a JSON number either way.
- **Signs (partner ledgers)**: `supplier_transactions` and
  `customer_transactions` store signed amounts — a `PURCHASE`/`SALE`
  increases the running balance, a `PAYMENT`/`RETURN`/negative
  `ADJUSTMENT` decreases it. `balance_after` is the authoritative running
  balance snapshot **after** the row.
- **Sync idempotency**: `sync_events.aggregate_id` is the globally-unique
  `event_id`; re-pushing the same `event_id` is skipped
  (`skipped_duplicates`), never applied twice.
- **Batch/lot**: sales deduct on-shelf lanes FEFO (soonest expiring first,
  NULL-expiry lanes untouched while any dated lane exists); cancellations
  and returns restore the exact lanes they consumed.

## Index

| Contract | Domain |
| --- | --- |
| `gst-vectors.json` | Worked GST examples; the server, the desktop till and the web till are all tested against this file |
| `common.api-response.json` | `{ success, message, data, meta }` envelope |
| `registers.open-session.json` | Open shift, session lifecycle/statuses |
| `registers.cash-movement.json` | In-register cash movements |
| `registers.reconcile.json` | Close + reconcile, expected-cash breakdown |
| `inventory.ledger.json` | Movement ledger (`/reports/ledger`) |
| `inventory.batches.json` | Batch/lot lanes (`/reports/batches`, receive assignments) |
| `sync.event.json` | `/sync/*` push/pull/status/retry + event payloads |
| `partner-ledgers.json` | Customer/supplier transactions, payments, adjustments, `payment_status` |
| `admin.backups.json` | Create/list/verify backup archives |
