# Enterprise Smart Retail ERP + POS + Business Intelligence System

Offline-first retail operating system for local marts, supermarkets, wholesale stores, warehouses, and multi-counter billing environments.

## Repository Layout

- `apps/pos_flutter`: desktop billing counter app
- `apps/mobile_flutter`: mobile inventory and scanning app
- `services/rust_api`: low-latency backend API and sync engine
- `services/python_analytics`: forecasting, BI processing, and dashboard summaries
- `shared/contracts`: cross-service payload and schema contracts
- `infra`: local infrastructure definitions
- `docs`: architecture notes and implementation slices

## Core Principles

- Billing must stay local, fast, and offline-capable.
- Analytics must never block billing.
- Writes sync in the background.
- Local infrastructure is the default operating mode.

## Current Scaffold

This workspace now contains the first project skeleton for the Smart Billing platform. The next implementation layer should wire Flutter POS to local SQLite, then connect background sync to the Rust API and PostgreSQL, while the Python analytics service handles dashboards and forecasting.

## Architecture

```text
Flutter POS
      ↓
SQLite Local Cache
      ↓
Sync Queue
      ↓
Rust Backend API
      ↓
PostgreSQL Main Database
      ↓
Python Analytics Engine
      ↓
Redis Cache
      ↓
Dashboard & Reports
```
