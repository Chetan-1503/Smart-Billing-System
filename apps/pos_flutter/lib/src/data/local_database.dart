import 'package:path/path.dart' as p;
import 'package:sqflite_common_ffi/sqflite_ffi.dart';

class LocalDatabase {
  static Future<Database> open() async {
    final databasePath = await databaseFactory.getDatabasesPath();
    final path = p.join(databasePath, 'smart_billing_pos.db');

    return databaseFactory.openDatabase(
      path,
      options: OpenDatabaseOptions(
        version: 2,
        onCreate: (db, version) async {
          await db.execute('''
            CREATE TABLE products (
              id INTEGER PRIMARY KEY AUTOINCREMENT,
              sku TEXT NOT NULL UNIQUE,
              name TEXT NOT NULL,
              price REAL NOT NULL
            )
          ''');

          await db.execute('''
            CREATE TABLE sales (
              id INTEGER PRIMARY KEY AUTOINCREMENT,
              created_at TEXT NOT NULL,
              status TEXT NOT NULL
            )
          ''');

          await db.execute('''
            CREATE TABLE sale_items (
              id INTEGER PRIMARY KEY AUTOINCREMENT,
              sale_id INTEGER NOT NULL,
              product_id INTEGER NOT NULL,
              quantity INTEGER NOT NULL,
              unit_price REAL NOT NULL,
              FOREIGN KEY (sale_id) REFERENCES sales(id)
            )
          ''');

          await db.execute('''
            CREATE TABLE sync_queue (
              id INTEGER PRIMARY KEY AUTOINCREMENT,
              event_id TEXT NOT NULL UNIQUE,
              device_id TEXT NOT NULL,
              event_type TEXT NOT NULL,
              payload TEXT NOT NULL,
              status TEXT NOT NULL,
              occurred_at TEXT NOT NULL,
              created_at TEXT NOT NULL,
              synced_at TEXT,
              last_error TEXT,
              retry_count INTEGER NOT NULL DEFAULT 0
            )
          ''');
        },
        onUpgrade: (db, oldVersion, newVersion) async {
          if (oldVersion < 2) {
            final columns = await db.rawQuery('PRAGMA table_info(sync_queue)');
            final columnNames = columns.map((column) => column['name'] as String).toSet();

            if (!columnNames.contains('event_id')) {
              await db.execute('ALTER TABLE sync_queue ADD COLUMN event_id TEXT');
            }
            if (!columnNames.contains('device_id')) {
              await db.execute('ALTER TABLE sync_queue ADD COLUMN device_id TEXT');
            }
            if (!columnNames.contains('occurred_at')) {
              await db.execute('ALTER TABLE sync_queue ADD COLUMN occurred_at TEXT');
            }
            if (!columnNames.contains('synced_at')) {
              await db.execute('ALTER TABLE sync_queue ADD COLUMN synced_at TEXT');
            }
            if (!columnNames.contains('last_error')) {
              await db.execute('ALTER TABLE sync_queue ADD COLUMN last_error TEXT');
            }
            if (!columnNames.contains('retry_count')) {
              await db.execute('ALTER TABLE sync_queue ADD COLUMN retry_count INTEGER NOT NULL DEFAULT 0');
            }
          }
        },
      ),
    );
  }
}