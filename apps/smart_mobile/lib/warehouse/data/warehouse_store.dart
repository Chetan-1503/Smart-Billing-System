import 'dart:convert';

import 'package:path/path.dart' as p;
import 'package:sqflite/sqflite.dart';

import '../models/inventory_item.dart';
import '../models/sync_queue_item.dart';

const _createInventory = '''
  CREATE TABLE inventory_items (
    sku TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    batch_no TEXT NOT NULL,
    expiry_label TEXT NOT NULL,
    on_hand REAL NOT NULL,
    reorder_point INTEGER NOT NULL,
    product_id TEXT,
    barcode TEXT,
    is_weighted INTEGER NOT NULL DEFAULT 0,
    quantity_precision INTEGER NOT NULL DEFAULT 0
  )
''';

class WarehouseStore {
  WarehouseStore._(this._database);

  final Database _database;

  static Future<WarehouseStore> open() async {
    final databasePath = await getDatabasesPath();
    final path = p.join(databasePath, 'smart_billing_mobile.db');

    final database = await openDatabase(
      path,
      version: 4,
      onCreate: (db, version) async {
        await db.execute(_createInventory);

        await db.execute('''
          CREATE TABLE task_history (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            activity_type TEXT NOT NULL,
            title TEXT NOT NULL,
            description TEXT NOT NULL,
            created_at TEXT NOT NULL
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
          await db.execute('''
            CREATE TABLE IF NOT EXISTS sync_queue (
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
        }
        if (oldVersion < 4) {
          // Only a cache of server data (and once, demo rows): start clean.
          await db.execute('DROP TABLE IF EXISTS inventory_items');
          await db.execute(_createInventory);
        }
      },
    );

    return WarehouseStore._(database);
  }

  /// Replace the cached catalog with what the server just sent.
  Future<void> replaceInventory(List<InventoryItem> items) async {
    final batch = _database.batch()..delete('inventory_items');
    for (final item in items) {
      batch.insert('inventory_items', _inventoryToMap(item));
    }
    await batch.commit(noResult: true);
  }

  Future<List<InventoryItem>> loadInventory() async {
    final rows = await _database.query('inventory_items', orderBy: 'name ASC');
    return rows
        .map(
          (row) => InventoryItem(
            sku: row['sku'] as String,
            name: row['name'] as String,
            batchNo: row['batch_no'] as String,
            expiryLabel: row['expiry_label'] as String,
            onHand: (row['on_hand'] as num).toDouble(),
            reorderPoint: row['reorder_point'] as int,
            productId: row['product_id'] as String?,
            barcode: row['barcode'] as String?,
            isWeighted: (row['is_weighted'] as int? ?? 0) != 0,
            quantityPrecision: row['quantity_precision'] as int? ?? 0,
          ),
        )
        .toList(growable: false);
  }

  Future<List<Map<String, String>>> loadTaskHistory() async {
    final rows = await _database.query(
      'task_history',
      orderBy: 'created_at DESC',
    );
    return rows
        .map(
          (row) => <String, String>{
            'activity_type': row['activity_type'] as String,
            'title': row['title'] as String,
            'description': row['description'] as String,
          },
        )
        .toList(growable: false);
  }

  Future<void> saveInventoryItem(InventoryItem item) async {
    await _database.insert(
      'inventory_items',
      _inventoryToMap(item),
      conflictAlgorithm: ConflictAlgorithm.replace,
    );
  }

  Future<void> appendTask({
    required String activityType,
    required String title,
    required String description,
  }) async {
    await _database.insert('task_history', {
      'activity_type': activityType,
      'title': title,
      'description': description,
      'created_at': DateTime.now().toIso8601String(),
    });
  }

  Future<void> enqueueSyncEvent({
    required String eventId,
    required String deviceId,
    required String eventType,
    required Map<String, Object?> payload,
  }) async {
    await _database.insert('sync_queue', {
      'event_id': eventId,
      'device_id': deviceId,
      'event_type': eventType,
      'payload': jsonEncode(payload),
      'status': 'pending',
      'occurred_at': DateTime.now().toUtc().toIso8601String(),
      'created_at': DateTime.now().toIso8601String(),
      'retry_count': 0,
    });
  }

  Future<List<SyncQueueItem>> loadPendingSyncEvents() async {
    final rows = await _database.query(
      'sync_queue',
      where: 'status IN (?, ?)',
      whereArgs: ['pending', 'failed'],
      orderBy: 'created_at ASC',
    );

    return rows
        .map(
          (row) => SyncQueueItem(
            id: row['id'] as int,
            eventId: row['event_id'] as String,
            deviceId: row['device_id'] as String,
            eventType: row['event_type'] as String,
            payload: row['payload'] as String,
            occurredAt: DateTime.parse(row['occurred_at'] as String),
            retryCount: (row['retry_count'] as int?) ?? 0,
          ),
        )
        .toList(growable: false);
  }

  Future<void> markEventsSynced(List<int> ids) async {
    if (ids.isEmpty) {
      return;
    }

    final placeholders = List.filled(ids.length, '?').join(', ');
    await _database.rawUpdate(
      'UPDATE sync_queue SET status = ?, synced_at = ?, last_error = NULL WHERE id IN ($placeholders)',
      ['synced', DateTime.now().toIso8601String(), ...ids],
    );
  }

  Future<void> markEventsFailed(List<int> ids, String errorMessage) async {
    if (ids.isEmpty) {
      return;
    }

    final placeholders = List.filled(ids.length, '?').join(', ');
    await _database.rawUpdate(
      'UPDATE sync_queue SET status = ?, retry_count = retry_count + 1, last_error = ? WHERE id IN ($placeholders)',
      ['failed', errorMessage, ...ids],
    );
  }

  Map<String, Object?> _inventoryToMap(InventoryItem item) {
    return {
      'sku': item.sku,
      'name': item.name,
      'batch_no': item.batchNo,
      'expiry_label': item.expiryLabel,
      'on_hand': item.onHand,
      'reorder_point': item.reorderPoint,
      'product_id': item.productId,
      'barcode': item.barcode,
      'is_weighted': item.isWeighted ? 1 : 0,
      'quantity_precision': item.quantityPrecision,
    };
  }
}
