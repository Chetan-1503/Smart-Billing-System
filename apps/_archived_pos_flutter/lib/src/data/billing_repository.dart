import 'dart:convert';
import 'package:sqflite_common_ffi/sqflite_ffi.dart';
import 'package:uuid/uuid.dart';

import '../models/cart_item.dart';
import '../models/held_bill.dart';
import '../models/payment_split.dart';
import '../models/product.dart';
import '../sync/sync_queue_item.dart';

class BillingRepository {
  BillingRepository(this._database, {required this.deviceId});

  final Database _database;
  final String deviceId;
  final Uuid _uuid = const Uuid();

  Future<void> seedDemoCatalog() async {
    final result = await _database.rawQuery('SELECT COUNT(*) as count FROM products');
    final count = result.first['count'] as int?;

    if (count != null && count > 0) {
      return;
    }

    final batch = _database.batch();
    batch.insert('products', {
      'sku': 'MILK-001',
      'barcode': '8901001000012',
      'name': 'Milk 1L',
      'price': 52.0,
      'gst_rate': 5.0,
    });
    batch.insert('products', {
      'sku': 'RICE-001',
      'barcode': '8901001000029',
      'name': 'Rice 5kg',
      'price': 310.0,
      'gst_rate': 5.0,
    });
    batch.insert('products', {
      'sku': 'SOAP-001',
      'barcode': '8901001000036',
      'name': 'Bath Soap 125g',
      'price': 28.0,
      'gst_rate': 18.0,
    });
    batch.insert('products', {
      'sku': 'OIL-001',
      'barcode': '8901001000043',
      'name': 'Sunflower Oil 1L',
      'price': 145.0,
      'gst_rate': 12.0,
    });
    batch.insert('products', {
      'sku': 'CHOCO-001',
      'barcode': '8901001000050',
      'name': 'Dark Chocolate 100g',
      'price': 90.0,
      'gst_rate': 18.0,
    });
    await batch.commit(noResult: true);
  }

  Future<List<Product>> loadProducts() async {
    final rows = await _database.query('products', orderBy: 'name ASC');
    return rows.map(_mapProduct).toList(growable: false);
  }

  Future<Product?> findProductByBarcode(String code) async {
    final cleanCode = code.trim();
    if (cleanCode.isEmpty) return null;

    final rows = await _database.query(
      'products',
      where: 'barcode = ? OR sku = ?',
      whereArgs: [cleanCode, cleanCode],
      limit: 1,
    );

    if (rows.isEmpty) return null;
    return _mapProduct(rows.first);
  }

  Product _mapProduct(Map<String, dynamic> row) {
    return Product(
      id: row['id'] as int,
      sku: row['sku'] as String,
      barcode: (row['barcode'] as String?) ?? row['sku'] as String,
      name: row['name'] as String,
      price: (row['price'] as num).toDouble(),
      gstRate: (row['gst_rate'] as num?)?.toDouble() ?? 18.0,
    );
  }

  Future<int> saveSale({
    required List<CartItem> items,
    required PaymentSplit paymentSplit,
    String? customerName,
    String? customerPhone,
  }) async {
    final billNo = 'INV-${DateTime.now().millisecondsSinceEpoch}';
    final subtotal = items.fold(0.0, (sum, i) => sum + i.grossSubtotal);
    final totalDiscount = items.fold(0.0, (sum, i) => sum + i.totalDiscount);
    final taxableAmount = items.fold(0.0, (sum, i) => sum + i.taxableAmount);
    final cgstAmount = items.fold(0.0, (sum, i) => sum + i.cgstAmount);
    final sgstAmount = items.fold(0.0, (sum, i) => sum + i.sgstAmount);
    final grandTotal = items.fold(0.0, (sum, i) => sum + i.lineTotal);

    return _database.transaction((txn) async {
      final saleId = await txn.insert('sales', {
        'bill_no': billNo,
        'customer_name': customerName,
        'customer_phone': customerPhone,
        'subtotal': subtotal,
        'discount_amount': totalDiscount,
        'taxable_amount': taxableAmount,
        'cgst_amount': cgstAmount,
        'sgst_amount': sgstAmount,
        'grand_total': grandTotal,
        'payment_split_json': jsonEncode(paymentSplit.toJson()),
        'created_at': DateTime.now().toIso8601String(),
        'status': 'queued',
      });

      final itemPayloads = <Map<String, dynamic>>[];

      for (final item in items) {
        await txn.insert('sale_items', {
          'sale_id': saleId,
          'product_id': item.product.id,
          'quantity': item.quantity,
          'unit_price': item.product.price,
          'discount_amount': item.discountAmount,
          'gst_rate': item.product.gstRate,
          'taxable_amount': item.taxableAmount,
          'cgst_amount': item.cgstAmount,
          'sgst_amount': item.sgstAmount,
          'line_total': item.lineTotal,
        });

        itemPayloads.add({
          'product_id': item.product.id,
          'sku': item.product.sku,
          'name': item.product.name,
          'quantity': item.quantity,
          'unit_price': item.product.price,
          'discount_amount': item.discountAmount,
          'gst_rate': item.product.gstRate,
          'line_total': item.lineTotal,
        });
      }

      final syncPayload = jsonEncode({
        'sale_id': saleId,
        'bill_no': billNo,
        'device_id': deviceId,
        'customer_name': customerName,
        'customer_phone': customerPhone,
        'subtotal': subtotal,
        'discount_amount': totalDiscount,
        'taxable_amount': taxableAmount,
        'cgst_amount': cgstAmount,
        'sgst_amount': sgstAmount,
        'grand_total': grandTotal,
        'payment_split': paymentSplit.toJson(),
        'items': itemPayloads,
        'created_at': DateTime.now().toIso8601String(),
      });

      await txn.insert('sync_queue', {
        'event_id': _uuid.v4(),
        'device_id': deviceId,
        'event_type': 'SALE_CREATED',
        'payload': syncPayload,
        'status': 'pending',
        'occurred_at': DateTime.now().toIso8601String(),
        'created_at': DateTime.now().toIso8601String(),
        'retry_count': 0,
      });

      return saleId;
    });
  }

  Future<int> holdBill(String referenceName, List<CartItem> items) async {
    final cartJson = jsonEncode(
      items
          .map((item) => {
                'product': {
                  'id': item.product.id,
                  'sku': item.product.sku,
                  'barcode': item.product.barcode,
                  'name': item.product.name,
                  'price': item.product.price,
                  'gst_rate': item.product.gstRate,
                },
                'quantity': item.quantity,
                'discount_amount': item.discountAmount,
              })
          .toList(),
    );

    return _database.insert('held_bills', {
      'reference_name': referenceName,
      'cart_json': cartJson,
      'created_at': DateTime.now().toIso8601String(),
    });
  }

  Future<List<HeldBill>> loadHeldBills() async {
    final rows = await _database.query('held_bills', orderBy: 'created_at DESC');
    final heldBills = <HeldBill>[];

    for (final row in rows) {
      final id = row['id'] as int;
      final refName = row['reference_name'] as String;
      final createdAt = DateTime.parse(row['created_at'] as String);
      final rawCartJson = jsonDecode(row['cart_json'] as String) as List<dynamic>;

      final items = rawCartJson.map((itemObj) {
        final pMap = itemObj['product'] as Map<String, dynamic>;
        final product = Product(
          id: pMap['id'] as int,
          sku: pMap['sku'] as String,
          barcode: (pMap['barcode'] as String?) ?? pMap['sku'] as String,
          name: pMap['name'] as String,
          price: (pMap['price'] as num).toDouble(),
          gstRate: (pMap['gst_rate'] as num?)?.toDouble() ?? 18.0,
        );

        return CartItem(
          product: product,
          quantity: itemObj['quantity'] as int,
          discountAmount: (itemObj['discount_amount'] as num?)?.toDouble() ?? 0.0,
        );
      }).toList();

      heldBills.add(HeldBill(
        id: id,
        referenceName: refName,
        items: items,
        createdAt: createdAt,
      ));
    }

    return heldBills;
  }

  Future<void> deleteHeldBill(int id) async {
    await _database.delete('held_bills', where: 'id = ?', whereArgs: [id]);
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
    if (ids.isEmpty) return;
    final placeholders = List.filled(ids.length, '?').join(', ');
    await _database.rawUpdate(
      'UPDATE sync_queue SET status = ?, synced_at = ?, last_error = NULL WHERE id IN ($placeholders)',
      ['synced', DateTime.now().toIso8601String(), ...ids],
    );
  }

  Future<void> markEventsFailed(List<int> ids, String errorMessage) async {
    if (ids.isEmpty) return;
    final placeholders = List.filled(ids.length, '?').join(', ');
    await _database.rawUpdate(
      'UPDATE sync_queue SET status = ?, retry_count = retry_count + 1, last_error = ? WHERE id IN ($placeholders)',
      ['failed', errorMessage, ...ids],
    );
  }
}