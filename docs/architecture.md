# Architecture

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

## Next implementation slices

1. POS billing shell
2. Rust health and auth API
3. SQLite sync queue model
4. PostgreSQL schema
5. Python forecasting service
6. Reporting dashboard
