import 'package:flutter/material.dart';
import 'package:uuid/uuid.dart';

import '../data/warehouse_store.dart';
import '../models/inventory_item.dart';
import '../models/sync_queue_item.dart';
import '../models/warehouse_task.dart';
import '../services/warehouse_sync_worker.dart';

class WarehouseController extends ChangeNotifier {
  WarehouseController._({required WarehouseStore store, required List<InventoryItem> inventory, required List<WarehouseTask> tasks})
      : _store = store,
        _inventory = inventory,
        _tasks = tasks;

  static Future<WarehouseController> load() async {
    final store = await WarehouseStore.open();
    await store.seedIfEmpty();
    final inventory = await store.loadInventory();
    final taskRows = await store.loadTaskHistory();
    final tasks = taskRows.map(_taskFromRow).toList(growable: false);
    return WarehouseController._(store: store, inventory: inventory, tasks: tasks);
  }

  final WarehouseStore _store;
  final List<InventoryItem> _inventory;
  final List<WarehouseTask> _tasks;
  final String _deviceId = const Uuid().v4();
  WarehouseSyncWorker? _syncWorker;

  List<InventoryItem> get inventory => List.unmodifiable(_inventory);

  List<WarehouseTask> get pendingTasks => List.unmodifiable(_tasks);

  List<InventoryItem> get stockAlerts => _inventory.where((item) => item.onHand <= item.reorderPoint).toList(growable: false);

  Future<void> registerScan(String barcode, int quantity) async {
    final index = _inventory.indexWhere((item) => item.sku == barcode || item.batchNo == barcode);
    if (index == -1) {
      await _recordTask(
        activityType: 'unknown_barcode',
        title: 'Unknown barcode',
        description: 'Scan ${barcode.toUpperCase()} is not mapped to an inventory item yet.',
        icon: Icons.help_outline,
      );
      await _queueInventoryEvent(
        eventType: 'BARCODE_SCAN_UNKNOWN',
        payload: {'barcode': barcode, 'quantity': quantity},
      );
      return;
    }

    final updatedItem = _inventory[index].copyWith(onHand: _inventory[index].onHand + quantity);
    _inventory[index] = updatedItem;
    await _store.saveInventoryItem(updatedItem);
    await _recordTask(
      activityType: 'stock_update',
      title: 'Stock updated',
      description: '${updatedItem.name} increased by $quantity units from scan $barcode.',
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
    await _queueInventoryEvent(
      eventType: 'STOCK_ADJUSTED',
      payload: {
        'sku': sku,
        'delta': delta,
        'new_on_hand': updatedItem.onHand,
      },
    );
    notifyListeners();
  }

  Future<void> resetDemoState() async {
    await _store.resetDemoData();
    final inventory = await _store.loadInventory();
    final tasks = await _store.loadTaskHistory();
    _inventory
      ..clear()
      ..addAll(inventory);
    _tasks
      ..clear()
      ..addAll(tasks);
    notifyListeners();
  }

  Future<void> startSyncLoop(Uri endpointUri) async {
    _syncWorker ??= WarehouseSyncWorker(store: _store, endpointUri: endpointUri);
    await _syncWorker!.start();
  }

  Future<void> syncNow(Uri endpointUri) async {
    _syncWorker ??= WarehouseSyncWorker(store: _store, endpointUri: endpointUri);
    await _syncWorker!.syncNow();
  }

  @override
  void dispose() {
    _syncWorker?.dispose();
    super.dispose();
  }

  void disposeSync() {
    _syncWorker?.dispose();
  }

  Future<void> _recordTask({
    required String activityType,
    required String title,
    required String description,
    required IconData icon,
  }) async {
    final task = WarehouseTask(title: title, description: description, icon: icon);
    _tasks.insert(0, task);
    await _store.appendTask(activityType: activityType, title: title, description: description);
    notifyListeners();
  }

  Future<void> _queueInventoryEvent({
    required String eventType,
    required Map<String, Object?> payload,
  }) async {
    await _store.enqueueSyncEvent(
      eventId: const Uuid().v4(),
      deviceId: _deviceId,
      eventType: eventType,
      payload: payload,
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