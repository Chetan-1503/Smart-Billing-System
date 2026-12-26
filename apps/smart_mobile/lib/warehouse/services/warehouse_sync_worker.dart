import 'dart:async';
import 'dart:convert';

import 'package:http/http.dart' as http;

import '../../core/api_client.dart';
import '../../core/session.dart';
import '../data/warehouse_store.dart';
import '../models/sync_diagnostics.dart';

/// Uploads queued warehouse events. An event leaves the queue only when the
/// server confirms that exact event; everything else is sent again. That is
/// safe because the server applies each event id once.
class WarehouseSyncWorker {
  WarehouseSyncWorker({
    required WarehouseStore store,
    required this.endpointUri,
    this.pollInterval = const Duration(seconds: 8),
  }) : _store = store;

  final WarehouseStore _store;
  final Uri endpointUri;
  final Duration pollInterval;

  Timer? _timer;
  bool _syncInProgress = false;

  Future<void> start() async {
    _timer ??= Timer.periodic(pollInterval, (_) => syncNow());
    await syncNow();
  }

  Future<void> syncNow() async {
    if (_syncInProgress || !Session.isActive) {
      return;
    }
    _syncInProgress = true;
    try {
      final pending = await _store.loadPendingSyncEvents();
      if (pending.isEmpty) {
        return;
      }
      final ids = {for (final event in pending) event.eventId: event.id};
      try {
        final response = await Session.send(
          ApiClient.baseUrl,
          (headers) => http
              .post(
                endpointUri,
                headers: headers,
                body: jsonEncode({
                  'events': [for (final event in pending) event.toJson()],
                }),
              )
              .timeout(const Duration(seconds: 20)),
        );
        if (response.statusCode != 200) {
          throw http.ClientException('HTTP ${response.statusCode}: ${response.body}');
        }

        final result = SyncIngestResult.fromJson(
          jsonDecode(response.body) as Map<String, dynamic>,
        );
        await _store.markEventsSynced([
          for (final event in result.results)
            if (event.isStored && ids.containsKey(event.eventId)) ids[event.eventId]!,
        ]);
        for (final event in result.results) {
          final id = ids[event.eventId];
          if (!event.isStored && id != null) {
            await _store.markEventsFailed([id], event.error ?? 'Rejected by server');
          }
        }
      } on Exception catch (error) {
        await _store.markEventsFailed(ids.values.toList(growable: false), error.toString());
      }
    } finally {
      _syncInProgress = false;
    }
  }

  void dispose() {
    _timer?.cancel();
  }
}
