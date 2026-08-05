import 'dart:async';
import 'dart:convert';

import 'package:http/http.dart' as http;

import '../data/warehouse_store.dart';

class WarehouseSyncWorker {
  WarehouseSyncWorker({required WarehouseStore store, required this.endpointUri, this.pollInterval = const Duration(seconds: 8)})
      : _store = store;

  final WarehouseStore _store;
  final Uri endpointUri;
  final Duration pollInterval;

  Timer? _timer;
  bool _syncInProgress = false;

  Future<void> start() async {
    await syncNow();
    _timer ??= Timer.periodic(pollInterval, (_) => syncNow());
  }

  Future<void> syncNow() async {
    if (_syncInProgress) {
      return;
    }

    _syncInProgress = true;
    try {
      final pendingEvents = await _store.loadPendingSyncEvents();
      if (pendingEvents.isEmpty) {
        return;
      }

      final response = await http.post(
        endpointUri,
        headers: const {'Content-Type': 'application/json'},
        body: jsonEncode({
          'events': pendingEvents.map((event) => event.toJson()).toList(growable: false),
        }),
      );

      if (response.statusCode >= 200 && response.statusCode < 300) {
        await _store.markEventsSynced(pendingEvents.map((event) => event.id).toList(growable: false));
      } else {
        await _store.markEventsFailed(
          pendingEvents.map((event) => event.id).toList(growable: false),
          'HTTP ${response.statusCode}: ${response.body}',
        );
      }
    } catch (error) {
      final pendingEvents = await _store.loadPendingSyncEvents();
      await _store.markEventsFailed(
        pendingEvents.map((event) => event.id).toList(growable: false),
        error.toString(),
      );
    } finally {
      _syncInProgress = false;
    }
  }

  void dispose() {
    _timer?.cancel();
  }
}