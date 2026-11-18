import 'dart:convert';

import 'package:flutter/material.dart';
import 'package:http/http.dart' as http;
import 'package:uuid/uuid.dart';

import '../../core/api_client.dart';
import '../data/warehouse_store.dart';
import '../models/inventory_item.dart';
import '../models/warehouse_task.dart';
import '../services/mobile_auth.dart';
import '../services/warehouse_sync_worker.dart';

class WarehouseController extends ChangeNotifier {
  WarehouseController._({
    required WarehouseStore store,
    required List<InventoryItem> inventory,
    required List<WarehouseTask> tasks,
  }) : _store = store,
       _inventory = inventory,
       _tasks = tasks;

  static Future<WarehouseController> load() async {
    final store = await WarehouseStore.open();
    await store.seedIfEmpty();
    final inventory = await store.loadInventory();
    final taskRows = await store.loadTaskHistory();
    final tasks = taskRows.map(_taskFromRow).toList(growable: false);
    return WarehouseController._(
      store: store,
      inventory: inventory,
      tasks: tasks,
    );
  }

  final WarehouseStore _store;
  final List<InventoryItem> _inventory;
  final List<WarehouseTask> _tasks;
  final String _deviceId = const Uuid().v4();
  WarehouseSyncWorker? _syncWorker;

  List<InventoryItem> get inventory => List.unmodifiable(_inventory);

  List<WarehouseTask> get pendingTasks => List.unmodifiable(_tasks);

  List<InventoryItem> get stockAlerts => _inventory
      .where((item) => item.isLowStock)
      .toList(growable: false);

  Future<void> registerScan(String barcode, int quantity) async {
    final index = _inventory.indexWhere(
      (item) => item.sku == barcode || item.batchNo == barcode,
    );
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

    final nextCount = (_inventory[index].onHand + delta).clamp(0, 999999);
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
      final expected = _inventory[index].onHand.toDouble();
      final roundedCount = item.roundQuantity(counted.clamp(0.0, 9999.0));
      final adjustmentQty = roundedCount - expected;
      if (adjustmentQty == 0) {
        continue;
      }

      final updatedItem = _inventory[index].copyWith(
        onHand: roundedCount.round().clamp(0, 999999),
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
    var productId = item.productId;
    if (productId == null || productId.isEmpty) {
      productId = (await _loadProductIndex())[sku]?.productId;
    }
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
        'adjusted_by': _deviceId,
      },
    );
  }

  Future<void> resetDemoState() async {
    await _store.resetDemoData();
    final inventory = await _store.loadInventory();
    final taskRows = await _store.loadTaskHistory();
    _inventory
      ..clear()
      ..addAll(inventory);
    _tasks
      ..clear()
      ..addAll(taskRows.map(_taskFromRow));
    notifyListeners();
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

  Map<String, _RemoteProduct>? _productIndex;

  /// Best-effort SKU → product id map, lazily fetched from GET /products and
  /// cached for the session. Offline/unauthenticated calls yield an empty map.
  Future<Map<String, _RemoteProduct>> _loadProductIndex() async {
    final cached = _productIndex;
    if (cached != null) {
      return cached;
    }
    try {
      final loggedIn = await MobileAuth.ensureLoggedIn();
      if (!loggedIn) {
        return const {};
      }
      final headers = MobileAuth.authHeaders();
      final response = await http
          .get(Uri.parse('${ApiClient.baseUrl}/products'), headers: headers)
          .timeout(const Duration(seconds: 8));
      if (response.statusCode < 200 || response.statusCode >= 300) {
        return const {};
      }
      final body =
          jsonDecode(utf8.decode(response.bodyBytes)) as Map<String, dynamic>;
      final data = body['data'] as List<dynamic>? ?? const [];
      final index = <String, _RemoteProduct>{};
      for (final item in data) {
        final map = item as Map<String, dynamic>;
        final sku = map['sku'] as String?;
        final productId = map['id'] as String?;
        if (sku == null || productId == null) {
          continue;
        }
        index[sku] = _RemoteProduct(
          productId: productId,
          isWeighted: map['is_weighted'] as bool? ?? false,
          quantityPrecision: map['quantity_precision'] as int? ?? 0,
        );
      }
      _productIndex = index;
      return index;
    } catch (_) {
      return const {};
    }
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

class _RemoteProduct {
  const _RemoteProduct({
    required this.productId,
    required this.isWeighted,
    required this.quantityPrecision,
  });

  final String productId;
  final bool isWeighted;
  final int quantityPrecision;
}
