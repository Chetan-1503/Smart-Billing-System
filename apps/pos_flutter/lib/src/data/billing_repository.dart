import 'package:sqflite_common_ffi/sqflite_ffi.dart';
import 'package:uuid/uuid.dart';

import '../models/cart_item.dart';
import '../models/product.dart';
import '../sync/sync_queue_item.dart';

class BillingRepository {
  BillingRepository(this._database, {required this.deviceId});

  final Database _database;
  final String deviceId;
  final Uuid _uuid = const Uuid();

  Future<void> seedDemoCatalog() async {
    final count = Sqflite.firstIntValue(
      await _database.rawQuery('SELECT COUNT(*) FROM products'),
    );

    if (count != null && count > 0) {
      return;
    }

    final batch = _database.batch();
    batch.insert('products', {'sku': 'MILK-001', 'name': 'Milk 1L', 'price': 52.0});
    batch.insert('products', {'sku': 'RICE-001', 'name': 'Rice 5kg', 'price': 310.0});
    batch.insert('products', {'sku': 'SOAP-001', 'name': 'Bath Soap', 'price': 28.0});
    await batch.commit(noResult: true);
  }

  Future<List<Product>> loadProducts() async {
    final rows = await _database.query('products', orderBy: 'name ASC');
    return rows
        .map(
          (row) => Product(
            id: row['id'] as int,
            sku: row['sku'] as String,
            name: row['name'] as String,
            price: (row['price'] as num).toDouble(),
          ),
        )
        .toList(growable: false);
  }

  Future<int> saveSale(List<CartItem> items) async {
    return _database.transaction((txn) async {
      final saleId = await txn.insert('sales', {
        'created_at': DateTime.now().toIso8601String(),
        'status': 'queued',
      });

      for (final item in items) {
        await txn.insert('sale_items', {
          'sale_id': saleId,
          'product_id': item.product.id,
          'quantity': item.quantity,
          'unit_price': item.product.price,
        });
      }

      await txn.insert('sync_queue', {
        'event_id': _uuid.v4(),
        'device_id': deviceId,
        'event_type': 'SALE_CREATED',
        'payload': '{"sale_id": $saleId}',
        'status': 'pending',
        'occurred_at': DateTime.now().toIso8601String(),
        'created_at': DateTime.now().toIso8601String(),
        'retry_count': 0,
      });

      return saleId;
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

    final placeholderList = List.filled(ids.length, '?').join(', ');
    await _database.rawUpdate(
      'UPDATE sync_queue SET status = ?, synced_at = ?, last_error = NULL WHERE id IN ($placeholderList)',
      ['synced', DateTime.now().toIso8601String(), ...ids],
    );
  }

  Future<void> markEventsFailed(List<int> ids, String errorMessage) async {
    if (ids.isEmpty) {
      return;
    }

    final placeholderList = List.filled(ids.length, '?').join(', ');
    await _database.rawUpdate(
      'UPDATE sync_queue SET status = ?, retry_count = retry_count + 1, last_error = ? WHERE id IN ($placeholderList)',
      ['failed', errorMessage, ...ids],
    );
  }
}