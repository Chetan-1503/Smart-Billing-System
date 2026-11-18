import 'dart:async';
import 'dart:convert';

import 'package:flutter/foundation.dart';
import 'package:http/http.dart' as http;

import '../data/warehouse_store.dart';
import '../models/sync_diagnostics.dart';
import 'mobile_auth.dart';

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

      // The API enforces JWT + SYNC_DEVICE on every route.
      final loggedIn = await MobileAuth.ensureLoggedIn();

      final headers = MobileAuth.authHeaders();

      final response = await http.post(
        endpointUri,
        headers: headers,
        body: jsonEncode({
          'events': pendingEvents
              .map((event) => event.toJson())
              .toList(growable: false),
        }),
      );

      if (response.statusCode == 401 && loggedIn) {
        // Token expired mid-session — refresh once and retry this batch.
        MobileAuth.logout();
        if (await MobileAuth.login()) {
          _syncInProgress = false;
          await syncNow();
          return;
        }
      }

      if (response.statusCode >= 200 && response.statusCode < 300) {
        // A 2xx means the server ingested the batch. Duplicate event_ids are
        // skipped server-side (skipped_duplicates) and count as success for
        // those items — re-pushed event_ids reuse the persisted aggregate_id,
        // so the server never applies them twice.
        final result = _parseIngestResult(response.body);
        debugPrint(
          'Sync push: accepted=${result?.accepted} processed=${result?.processed} '
          'skipped_duplicates=${result?.skippedDuplicates} status=${result?.status}',
        );
        await _store.markEventsSynced(
          pendingEvents.map((event) => event.id).toList(growable: false),
        );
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

  SyncIngestResult? _parseIngestResult(String body) {
    try {
      final decoded = jsonDecode(body);
      final data = decoded is Map<String, dynamic> ? decoded['data'] : decoded;
      if (data is Map<String, dynamic>) {
        return SyncIngestResult.fromJson(data);
      }
    } catch (_) {
      // Non-JSON error body — the caller already treats non-2xx as failure.
    }
    return null;
  }
}
