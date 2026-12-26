import 'dart:convert';

import 'package:flutter/material.dart';
import 'package:http/http.dart' as http;
import 'package:shared_preferences/shared_preferences.dart';
import 'package:uuid/uuid.dart';

import '../../core/api_client.dart';
import '../../core/session.dart';
import '../data/warehouse_store.dart';
import '../models/batch_lane.dart';
import '../models/inventory_item.dart';
import '../models/warehouse_task.dart';
import '../services/warehouse_sync_worker.dart';

class WarehouseController extends ChangeNotifier {
  WarehouseController._({
    required WarehouseStore store,
    required List<InventoryItem> inventory,
    required List<WarehouseTask> tasks,
    required String deviceId,
  }) : _store = store,
       _inventory = inventory,
       _tasks = tasks,
       _deviceId = deviceId;

  static Future<WarehouseController> load() async {
    final store = await WarehouseStore.open();
    final inventory = await store.loadInventory();
    final taskRows = await store.loadTaskHistory();
    final tasks = taskRows.map(_taskFromRow).toList();
    final prefs = await SharedPreferences.getInstance();
    final deviceId = prefs.getString('device_id') ?? 'mobile-${const Uuid().v4()}';
    await prefs.setString('device_id', deviceId);
    return WarehouseController._(
      store: store,
      inventory: inventory,
      tasks: tasks,
      deviceId: deviceId,
    );
  }

  /// Download products, stock and batches. Offline, the last copy stays.
  Future<bool> refresh() async {
    try {
      final products = await _getList('/products');
      final batches = await _nextBatches();
      // Counts still waiting to upload are not in the server's figures yet.
      if ((await _store.loadPendingSyncEvents()).isNotEmpty) {
        return true;
      }
      final items = [
        for (final json in products.cast<Map<String, dynamic>>())
          InventoryItem(
            sku: json['sku'] as String,
            name: json['name'] as String,
            productId: json['id'] as String,
            barcode: json['barcode'] as String?,
            batchNo: batches[json['id']]?.batchNo ?? '-',
            expiryLabel: batches[json['id']]?.expiryDate ?? 'No expiry',
            onHand: (json['stock_quantity'] as num).toDouble(),
            reorderPoint: json['min_stock_level'] as int? ?? 0,
            isWeighted: json['is_weighted'] as bool? ?? false,
            quantityPrecision: json['quantity_precision'] as int? ?? 0,
          ),
      ];
      await _store.replaceInventory(items);
      _inventory
        ..clear()
        ..addAll(items);
      notifyListeners();
      return true;
    } on Exception catch (error) {
      debugPrint('Warehouse refresh failed: $error');
      return false;
    }
  }

  /// The batch that expires first, per product. Needs report access, so
  /// roles without it simply see no batch details.
  Future<Map<String, BatchLane>> _nextBatches() async {
    final next = <String, BatchLane>{};
    try {
      for (final json in await _getList('/reports/batches?limit=5000')) {
        final lane = BatchLane.fromJson(json as Map<String, dynamic>);
        if (!lane.isEmpty && lane.productId != null) {
          next.putIfAbsent(lane.productId!, () => lane); // sorted by expiry
        }
      }
    } on Exception catch (error) {
      debugPrint('Batches unavailable: $error');
    }
    return next;
  }

  Future<List<dynamic>> _getList(String path) async {
    final response = await Session.send(
      ApiClient.baseUrl,
      (headers) => http
          .get(Uri.parse('${ApiClient.baseUrl}$path'), headers: headers)
          .timeout(const Duration(seconds: 15)),
    );
    if (response.statusCode != 200) {
      throw http.ClientException('HTTP ${response.statusCode} for $path');
    }
    final body = jsonDecode(utf8.decode(response.bodyBytes)) as Map<String, dynamic>;
    return body['data'] as List<dynamic>? ?? const [];
  }

  final WarehouseStore _store;
  final List<InventoryItem> _inventory;
  final List<WarehouseTask> _tasks;
  final String _deviceId;
  WarehouseSyncWorker? _syncWorker;

  List<InventoryItem> get inventory => List.unmodifiable(_inventory);

  List<WarehouseTask> get pendingTasks => List.unmodifiable(_tasks);

  List<InventoryItem> get stockAlerts => _inventory
      .where((item) => item.isLowStock)
      .toList(growable: false);

  Future<void> registerScan(String barcode, int quantity) async {
    final index = _inventory.indexWhere((item) => item.matches(barcode));
    if (index == -1) {
      await _recordTask(
        activityType: 'unknown_barcode',
        title: 'Unknown barcode',
        description:
            'Scan ${barcode.toUpperCase()} is not mapped to an inventory item yet.',
        icon: Icons.help_outline,
      );
      await _queueInventoryEvent(
        eventType: 'BARCODE_SCAN_UNKNOWN',
        payload: {'barcode': barcode, 'quantity': quantity},
      );
      return;
    }

    final updatedItem = _inventory[index].copyWith(
      onHand: _inventory[index].onHand + quantity,
    );
    _inventory[index] = updatedItem;
    await _store.saveInventoryItem(updatedItem);
    await _recordTask(
      activityType: 'stock_update',
      title: 'Stock updated',
      description:
          '${updatedItem.name} increased by $quantity units from scan $barcode.',
      icon: Icons.check_circle_outline,
    );
    await _queueInventoryEvent(
      eventType: 'INVENTORY_SCANNED',
      payload: {
        'barcode': barcode,
        'sku': updatedItem.sku,
        'quantity': quantity,
        'new_on_hand': updatedItem.onHand,
      },
    );
    notifyListeners();
  }

  Future<void> adjustStock(String sku, int delta) async {
    final index = _inventory.indexWhere((item) => item.sku == sku);
    if (index == -1) {
      return;
    }

    final nextCount = (_inventory[index].onHand + delta).clamp(0.0, 999999.0);
    final updatedItem = _inventory[index].copyWith(onHand: nextCount);
    _inventory[index] = updatedItem;
    await _store.saveInventoryItem(updatedItem);
    await _recordTask(
      activityType: delta >= 0 ? 'restock' : 'stock_reduction',
      title: delta >= 0 ? 'Stock increased' : 'Stock reduced',
      description: '${updatedItem.name} changed by $delta units.',
      icon: delta >= 0 ? Icons.add_circle_outline : Icons.remove_circle_outline,
    );
    await enqueueStockAdjustment(
      sku: sku,
      adjustmentQty: delta,
      reason: delta >= 0 ? 'RESTOCK' : 'STOCK_REDUCTION',
    );
    notifyListeners();
  }

  /// Commits a physical stock audit: for every SKU with a recorded (touched)
  /// physical count, applies the SIGNED delta `counted - expected` locally and
  /// enqueues a STOCK_ADJUSTED sync event with that signed, non-zero delta.
  /// The server merges these deltas additively — never last-write-wins.
  Future<void> submitStockAudit(Map<String, double> physicalCounts) async {
    for (final item in _inventory.toList(growable: false)) {
      final counted = physicalCounts[item.sku];
      if (counted == null) {
        continue; // Not touched by this audit pass — leave stock as-is.
      }

      final index = _inventory.indexWhere((i) => i.sku == item.sku);
      final expected = _inventory[index].onHand;
      final roundedCount = item.roundQuantity(counted.clamp(0.0, 9999.0));
      // Rounded again: 0.3 - 0.1 is not exactly 0.2 in floating point.
      final adjustmentQty = item.roundQuantity(roundedCount - expected);
      if (adjustmentQty == 0) {
        continue;
      }

      final updatedItem = _inventory[index].copyWith(
        onHand: roundedCount,
      );
      _inventory[index] = updatedItem;
      await _store.saveInventoryItem(updatedItem);
      await _recordTask(
        activityType: adjustmentQty > 0
            ? 'stock_audit_increase'
            : 'stock_audit_decrease',
        title: 'Audit: ${updatedItem.name}',
        description:
            'Counted $roundedCount vs expected $expected → $adjustmentQty units.',
        icon: adjustmentQty > 0
            ? Icons.add_circle_outline
            : Icons.remove_circle_outline,
      );
      await enqueueStockAdjustment(
        sku: item.sku,
        adjustmentQty: adjustmentQty,
        reason: 'COUNT_DIFFERENCE',
      );
    }
    notifyListeners();
  }

  /// Enqueues a STOCK_ADJUSTED sync event carrying a signed, non-zero
  /// adjustment_qty. The event_id is minted once here and reused for every
  /// retry (it is persisted on the queue row), so re-pushes are idempotent.
  Future<void> enqueueStockAdjustment({
    required String sku,
    required num adjustmentQty,
    required String reason,
  }) async {
    if (adjustmentQty == 0) {
      return;
    }

    final index = _inventory.indexWhere((item) => item.sku == sku);
    if (index == -1) {
      return;
    }

    final item = _inventory[index];
    final productId = item.productId;
    if (productId == null || productId.isEmpty) {
      await _recordTask(
        activityType: 'sync_skipped',
        title: 'Sync skipped',
        description:
            'No product id for $sku (${item.name}) — $reason adjustment not queued.',
        icon: Icons.sync_problem,
      );
      return;
    }

    final eventId = const Uuid().v4();
    await _store.enqueueSyncEvent(
      eventId: eventId,
      deviceId: _deviceId,
      eventType: 'STOCK_ADJUSTED',
      payload: {
        'event_id': eventId,
        'product_id': productId,
        'adjustment_qty': adjustmentQty,
        'reason': reason,
      },
    );
  }

  Future<void> startSyncLoop(Uri endpointUri) async {
    _syncWorker ??= WarehouseSyncWorker(
      store: _store,
      endpointUri: endpointUri,
    );
    await _syncWorker!.start();
  }

  Future<void> syncNow(Uri endpointUri) async {
    _syncWorker ??= WarehouseSyncWorker(
      store: _store,
      endpointUri: endpointUri,
    );
    await _syncWorker!.syncNow();
  }

  @override
  void dispose() {
    _syncWorker?.dispose();
    super.dispose();
  }

  Future<void> _recordTask({
    required String activityType,
    required String title,
    required String description,
    required IconData icon,
  }) async {
    final task = WarehouseTask(
      title: title,
      description: description,
      icon: icon,
    );
    _tasks.insert(0, task);
    await _store.appendTask(
      activityType: activityType,
      title: title,
      description: description,
    );
    notifyListeners();
  }

  Future<void> _queueInventoryEvent({
    required String eventType,
    required Map<String, Object?> payload,
  }) async {
    // Mint the idempotency key once and reuse it both as the queue row's
    // event_id AND inside the payload — the server dedupes on either.
    final eventId = const Uuid().v4();
    await _store.enqueueSyncEvent(
      eventId: eventId,
      deviceId: _deviceId,
      eventType: eventType,
      payload: {...payload, 'event_id': eventId},
    );
  }

  static IconData iconForActivity(String activityType) {
    switch (activityType) {
      case 'unknown_barcode':
        return Icons.help_outline;
      case 'stock_update':
        return Icons.check_circle_outline;
      case 'restock':
        return Icons.add_circle_outline;
      case 'stock_reduction':
        return Icons.remove_circle_outline;
      default:
        return Icons.inventory_2_outlined;
    }
  }

  static WarehouseTask _taskFromRow(Map<String, String> row) {
    return WarehouseTask(
      title: row['title'] ?? 'Task',
      description: row['description'] ?? '',
      icon: iconForActivity(row['activity_type'] ?? ''),
    );
  }
}
