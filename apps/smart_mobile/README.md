# S-Mart Mobile

Warehouse companion app: scan goods in, audit shelves, track expiry dates. Works offline and syncs later.

```bash
flutter pub get
flutter test
flutter run --dart-define=API_BASE=http://<server-ip>:8000
```

Without `API_BASE` the Android emulator uses `10.0.2.2:8000`. Sign in with any S-Mart user; stock audits need the `STOCK_ADJUST` permission.
