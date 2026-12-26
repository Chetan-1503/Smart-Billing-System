<div align="center">

# S-Mart: Smart Billing System

**A complete shop system: billing counter, stock, accounts and reports.<br>The till keeps selling when the internet goes down.**

[![CI](https://github.com/Chetan-1503/Smart-Billing-System/actions/workflows/ci.yml/badge.svg)](https://github.com/Chetan-1503/Smart-Billing-System/actions/workflows/ci.yml)
![Rust](https://img.shields.io/badge/API-Rust%20%2B%20Axum-b7410e)
![PostgreSQL](https://img.shields.io/badge/Database-PostgreSQL-336791)
![.NET](https://img.shields.io/badge/Desktop%20till-C%23%20%2B%20WPF-512bd4)
![React](https://img.shields.io/badge/Dashboard-React%20%2B%20TypeScript-0a7ea4)
![Flutter](https://img.shields.io/badge/Mobile-Flutter-027dfd)
![Python](https://img.shields.io/badge/Forecasts-Python-3776ab)

[Try it](#try-it-in-one-command) · [What it does](#what-it-does) · [How it works](#how-it-works) · [Hard problems](#the-hard-problems) · [Tests](#tests)

</div>

![Dashboard with today's sales, revenue trend, monthly profit and the latest bills](docs/images/dashboard.png)

## The problem

In a small supermarket, a queue forms the moment billing stops. If the till depends on the internet, a dropped connection closes the shop. If every till works alone, nobody knows the real stock, the real cash or the real profit.

S-Mart does both jobs. Each till bills from its own local database, and everything flows into one central system as soon as there is a connection.

## Try it in one command

You need [Docker](https://docs.docker.com/get-docker/). The first build takes a few minutes.

```bash
git clone https://github.com/Chetan-1503/Smart-Billing-System.git
cd Smart-Billing-System
docker compose up --build
```

Open **http://localhost:4173**. A demo shop with three months of sales is loaded for you.

| Sign in as | Password | You see |
|---|---|---|
| `admin` | `admin123` | Everything |
| `manager` | `manager123` | Daily operations and reports |
| `cashier` | `cashier123` | Only the billing counter |

**See it live:** open the dashboard as `admin` in one window and bill something as `cashier` in a private window. The dashboard updates by itself.

## What it does

| | |
|---|---|
| **Billing** | Barcode or name search, loose goods by weight, discounts, cash / UPI / card / split / credit, hold and resume, keyboard shortcuts, thermal receipts |
| **Stock** | Batches with expiry dates, oldest expiry sold first, low-stock alerts, shelf counts, a ledger of every movement |
| **Money** | Cash drawer shifts, customer credit with limits, supplier dues, expenses, profit and loss |
| **Tax** | GST-inclusive prices, CGST/SGST split, GST report by rate and HSN code with CSV export |
| **Planning** | Demand forecast, reorder suggestions, dead-stock report |
| **Control** | Six roles, permission checks on every request, audit log, backup and restore |

| Billing counter | GST report |
|---|---|
| ![Billing counter with six items in the basket](docs/images/pos.png) | ![GST report by rate and HSN code](docs/images/gst.png) |

![Insights page in dark mode with product velocity and reorder suggestions](docs/images/insights-dark.png)

## How it works

```mermaid
flowchart LR
    subgraph Shop floor
        T["Desktop till<br/>C# + WPF"] <--> L[("SQLite<br/>on the till")]
        M["Phone app<br/>Flutter"]
    end
    subgraph Office
        W["Dashboard<br/>React"]
    end
    T -- "bills, even hours later" --> A
    M -- "stock counts" --> A
    W <-- "REST + live updates" --> A
    A["API<br/>Rust + Axum"] <--> P[("PostgreSQL")]
    F["Forecasts<br/>Python + FastAPI"] --> P
    W --> F
```

1. The till saves the bill to SQLite and prints it. **No network is involved.**
2. A background worker uploads the bill when it can, and keeps trying until the server confirms that exact bill.
3. The server records the sale, takes the stock from the right batches, updates the cash drawer and tells every open screen.

More detail, including the data model: [docs/architecture.md](docs/architecture.md)

## The hard problems

These are the parts that are easy to get wrong in a billing system, and how each one is solved here.

| What can go wrong | How it is handled | Code |
|---|---|---|
| The connection drops mid-upload, so the till sends the bill again and it is **counted twice** | Every bill has a unique ID. Storing the ID and applying the sale happen in one database transaction, so a repeat changes nothing | [`sync/engine.rs`](services/rust_api/src/sync/engine.rs) |
| Two tills sell the **last packet** at the same moment | Rows are locked in a fixed order: one sale wins, the other gets a clear message, and they cannot deadlock | [`inventory/fefo.rs`](services/rust_api/src/inventory/fefo.rs) |
| Decimal rounding makes **totals differ by a paisa** | Money is calculated in whole paise. The server, the desktop till and the web till are all tested against [one shared file](shared/contracts/gst-vectors.json) | [`common/money.rs`](services/rust_api/src/common/money.rs) |
| An offline sale turns out to **exceed the stock** or the customer's credit limit | The goods have already left, so the bill is never refused. It is recorded and flagged in the audit log | [`sync/engine.rs`](services/rust_api/src/sync/engine.rs) |
| Someone returns **more than they bought**, or for a higher price | The refund is worked out from what was actually paid, and past returns are counted | [`returns/mod.rs`](services/rust_api/src/returns/mod.rs) |
| Prices change and **old profit figures change too** | The cost of each item is stored with the sale | [`billing/mod.rs`](services/rust_api/src/billing/mod.rs) |
| A role is edited but the user **keeps the old access** | Permissions are checked on the server for every request, and routes without a rule are denied | [`middleware/rbac.rs`](services/rust_api/src/middleware/rbac.rs) |

## Tests

Every push builds and tests all five parts, and starts the Docker demo from zero. See [the CI runs](https://github.com/Chetan-1503/Smart-Billing-System/actions).

| Part | What is tested | Run it |
|---|---|---|
| API | Real PostgreSQL: concurrent sales, repeated uploads, returns, permissions, profit | `cargo test` in `services/rust_api` |
| Desktop till | Offline login, bills surviving failed uploads, GST | `dotnet test` in `apps/pos_wpf` |
| Dashboard | GST arithmetic, types, lint | `npm test` in `apps/admin_react` |
| Mobile | Scanning, weighed quantities, rejected uploads | `flutter test` in `apps/smart_mobile` |
| Forecasts | Forecast maths and every URL the dashboard uses | `pytest` in `services/analytics` |

The API tests need a PostgreSQL database named `smart_billing_test`, with user and password `smart_billing`. Without it, they are skipped.

## Run the parts yourself

<details>
<summary><b>Without Docker</b></summary>

You need Rust, Node 24, Python 3.13 and PostgreSQL.

```bash
# 1. Database (once)
psql -U postgres -c "CREATE USER smart_billing PASSWORD 'smart_billing'"
psql -U postgres -c "CREATE DATABASE smart_billing OWNER smart_billing"

# 2. API on :8000. It creates and updates its own tables.
cd services/rust_api && cargo run

# 3. Demo data (optional, in a new terminal)
python demo/seed.py

# 4. Dashboard on :4173
cd apps/admin_react && npm ci && npm run build && npm run preview -- --port 4173

# 5. Forecasts on :8100
cd services/analytics && pip install -r requirements.txt && python main.py
```
</details>

<details>
<summary><b>Desktop till (Windows, .NET 9)</b></summary>

```powershell
cd apps/pos_wpf
$env:SMART_TERMINAL_CODE = "P01"   # give every till its own code
dotnet run --project src/SMart.POS
```

Sign in once while online. After that, the same person can sign in offline for seven days.
</details>

<details>
<summary><b>Phone app (Flutter)</b></summary>

```bash
cd apps/smart_mobile
flutter run --dart-define=API_BASE=http://<server-ip>:8000
```
</details>

<details>
<summary><b>Settings for real use</b></summary>

| Variable | Meaning | Default |
|---|---|---|
| `DATABASE_URL` | PostgreSQL address | local `smart_billing` |
| `JWT_SECRET` | Signs login tokens | random, saved to `.jwt_secret` |
| `STORE_TIME_ZONE` | Decides which day a sale belongs to | `Asia/Kolkata` |
| `CORS_ORIGINS` | Dashboard addresses allowed to call the API | `localhost:4173` and `:5173` |

Change the `admin` password and the database password, and put HTTPS in front of the API.
</details>

## Repository

```
apps/
  pos_wpf/         Desktop till (C#, WPF, SQLite)
  admin_react/     Office dashboard and web till (React, TypeScript)
  smart_mobile/    Phone app for the stock room (Flutter)
services/
  rust_api/        API, business rules and database schema (Rust)
  analytics/       Forecasts (Python)
shared/contracts/  Message formats and shared GST test cases
demo/              Script that fills the demo shop through the public API
docs/              Architecture
```

## Author

**Chetan Kenchgoudar**, Computer Science Engineering student. Released under the [MIT License](LICENSE).
