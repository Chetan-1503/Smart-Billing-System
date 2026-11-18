import 'dart:convert';

import 'package:path/path.dart' as p;
import 'package:sqflite/sqflite.dart';

import '../models/inventory_item.dart';
import '../models/sync_queue_item.dart';

class WarehouseStore {
  WarehouseStore._(this._database);

  final Database _database;

  static Future<WarehouseStore> open() async {
    final databasePath = await getDatabasesPath();
    final path = p.join(databasePath, 'smart_billing_mobile.db');

    final database = await openDatabase(
      path,
      version: 3,
      onCreate: (db, version) async {
        await db.execute('''
          CREATE TABLE inventory_items (
            sku TEXT PRIMARY KEY,
            name TEXT NOT NULL,
            batch_no TEXT NOT NULL,
            expiry_label TEXT NOT NULL,
            on_hand INTEGER NOT NULL,
            reorder_point INTEGER NOT NULL,
            product_id TEXT,
            is_weighted INTEGER NOT NULL DEFAULT 0,
            quantity_precision INTEGER NOT NULL DEFAULT 0
          )
        ''');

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
        if (oldVersion < 3) {
          await db.execute(
            'ALTER TABLE inventory_items ADD COLUMN product_id TEXT',
          );
          await db.execute(
            'ALTER TABLE inventory_items ADD COLUMN is_weighted INTEGER NOT NULL DEFAULT 0',
          );
          await db.execute(
            'ALTER TABLE inventory_items ADD COLUMN quantity_precision INTEGER NOT NULL DEFAULT 0',
          );
        }
      },
    );

    return WarehouseStore._(database);
  }

  Future<void> seedIfEmpty() async {
    final count =
        Sqflite.firstIntValue(
          await _database.rawQuery('SELECT COUNT(*) FROM inventory_items'),
        ) ??
        0;
    if (count > 0) {
      return;
    }

    final batch = _database.batch();
    batch.insert(
      'inventory_items',
      _seedInventory('MILK-001', 'Milk 1L', 'BATCH001', '20 Aug 2026', 12, 15),
    );
    batch.insert(
      'inventory_items',
      _seedInventory(
        'RICE-001',
        'Rice 5kg',
        'BATCH110',
        '12 Dec 2026',
        34,
        10,
        isWeighted: true,
        quantityPrecision: 2,
      ),
    );
    batch.insert(
      'inventory_items',
      _seedInventory('SOAP-001', 'Bath Soap', 'BATCH501', '04 Oct 2027', 8, 12),
    );
    await batch.commit(noResult: true);

    await appendTask(
      activityType: 'seed',
      title: 'Warehouse loaded',
      description: 'Demo inventory has been seeded into local storage.',
    );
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
            onHand: row['on_hand'] as int,
            reorderPoint: row['reorder_point'] as int,
            productId: row['product_id'] as String?,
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
      'occurred_at': DateTime.now().toIso8601String(),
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

  Future<void> resetDemoData() async {
    await _database.delete('task_history');
    await _database.delete('inventory_items');
    await seedIfEmpty();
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
      'is_weighted': item.isWeighted ? 1 : 0,
      'quantity_precision': item.quantityPrecision,
    };
  }

  Map<String, Object?> _seedInventory(
    String sku,
    String name,
    String batchNo,
    String expiryLabel,
    int onHand,
    int reorderPoint, {
    bool isWeighted = false,
    int quantityPrecision = 0,
  }) {
    return {
      'sku': sku,
      'name': name,
      'batch_no': batchNo,
      'expiry_label': expiryLabel,
      'on_hand': onHand,
      'reorder_point': reorderPoint,
      'product_id': null,
      'is_weighted': isWeighted ? 1 : 0,
      'quantity_precision': quantityPrecision,
    };
  }
}
