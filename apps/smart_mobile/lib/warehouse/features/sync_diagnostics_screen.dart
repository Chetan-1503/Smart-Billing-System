import 'dart:convert';

import 'package:flutter/material.dart';
import 'package:http/http.dart' as http;

import '../../core/api_client.dart';
import '../../theme.dart';
import '../models/sync_diagnostics.dart';
import '../services/mobile_auth.dart';

/// Lightweight sync health view backed by the server-side sync log:
/// pending/processed/failed counts (GET /sync/status), the last N events
/// (GET /sync/events) and a retry action for failed events
/// (POST /sync/events/{id}/retry).
class SyncDiagnosticsScreen extends StatefulWidget {
  const SyncDiagnosticsScreen({super.key});

  @override
  State<SyncDiagnosticsScreen> createState() => _SyncDiagnosticsScreenState();
}

class _SyncDiagnosticsScreenState extends State<SyncDiagnosticsScreen> {
  bool _loading = true;
  String? _error;
  SyncStatus? _status;
  List<SyncLogEntry> _events = const [];

  @override
  void initState() {
    super.initState();
    _load();
  }

  Future<Map<String, String>?> _authHeaders() async {
    final ok = await MobileAuth.ensureLoggedIn();
    if (!ok) {
      return null;
    }
    return MobileAuth.authHeaders();
  }

  Object? _unwrap(http.Response res) {
    final decoded = jsonDecode(utf8.decode(res.bodyBytes));
    return decoded is Map<String, dynamic> ? decoded['data'] : decoded;
  }

  Future<void> _load() async {
    setState(() {
      _loading = true;
      _error = null;
    });
    try {
      final headers = await _authHeaders();
      if (headers == null) {
        if (mounted) {
          setState(() {
            _loading = false;
            _error = 'Not authenticated to the sync API.';
          });
        }
        return;
      }
      if (!mounted) {
        return;
      }

      final statusRes = await http.get(
        Uri.parse('${ApiClient.baseUrl}/sync/status'),
        headers: headers,
      );
      final eventsRes = await http.get(
        Uri.parse('${ApiClient.baseUrl}/sync/events?limit=20'),
        headers: headers,
      );
      if (statusRes.statusCode < 200 || statusRes.statusCode >= 300) {
        throw Exception('GET /sync/status → HTTP ${statusRes.statusCode}');
      }
      if (eventsRes.statusCode < 200 || eventsRes.statusCode >= 300) {
        throw Exception('GET /sync/events → HTTP ${eventsRes.statusCode}');
      }

      final statusData = _unwrap(statusRes);
      final eventsData = _unwrap(eventsRes);
      if (!mounted) {
        return;
      }
      setState(() {
        _loading = false;
        _status = statusData is Map<String, dynamic>
            ? SyncStatus.fromJson(statusData)
            : null;
        _events = eventsData is List
            ? eventsData
                  .whereType<Map<String, dynamic>>()
                  .map(SyncLogEntry.fromJson)
                  .toList()
            : const <SyncLogEntry>[];
      });
    } catch (e) {
      if (!mounted) {
        return;
      }
      setState(() {
        _loading = false;
        _error = e.toString();
      });
    }
  }

  Future<void> _retry(SyncLogEntry entry) async {
    try {
      final headers = await _authHeaders();
      if (headers == null || !mounted) {
        return;
      }
      final res = await http.post(
        Uri.parse('${ApiClient.baseUrl}/sync/events/${entry.id}/retry'),
        headers: headers,
      );
      if (!mounted) {
        return;
      }
      final ok = res.statusCode >= 200 && res.statusCode < 300;
      ScaffoldMessenger.of(context).showSnackBar(
        SnackBar(
          content: Text(
            ok
                ? 'Event ${entry.eventType} retried successfully.'
                : 'Retry failed for ${entry.eventType}: ${res.body}',
          ),
        ),
      );
      await _load();
    } catch (e) {
      if (!mounted) {
        return;
      }
      ScaffoldMessenger.of(
        context,
      ).showSnackBar(SnackBar(content: Text('Retry error: $e')));
    }
  }

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      appBar: AppBar(title: const Text('Sync Diagnostics')),
      body: _buildBody(context),
    );
  }

  Widget _buildBody(BuildContext context) {
    if (_loading) {
      return const Center(child: CircularProgressIndicator());
    }
    if (_error != null) {
      return Center(
        child: Padding(
          padding: const EdgeInsets.all(24),
          child: Column(
            mainAxisSize: MainAxisSize.min,
            children: [
              const Icon(Icons.cloud_off, size: 48, color: Colors.grey),
              const SizedBox(height: 12),
              Text(_error!, textAlign: TextAlign.center),
              const SizedBox(height: 12),
              FilledButton(onPressed: _load, child: const Text('Retry')),
            ],
          ),
        ),
      );
    }

    final status = _status;
    return RefreshIndicator(
      onRefresh: _load,
      child: ListView(
        padding: const EdgeInsets.all(16),
        children: [
          if (status != null) _buildStatusCard(context, status),
          const SizedBox(height: 16),
          Text('Recent Events', style: Theme.of(context).textTheme.titleLarge),
          const SizedBox(height: 8),
          if (_events.isEmpty)
            const Card(
              child: Padding(
                padding: EdgeInsets.all(16),
                child: Text('No sync events found on the server.'),
              ),
            )
          else
            ..._events.map(
              (event) => _EventTile(event: event, onRetry: _retry),
            ),
        ],
      ),
    );
  }

  Widget _buildStatusCard(BuildContext context, SyncStatus status) {
    return Card(
      child: Padding(
        padding: const EdgeInsets.all(16),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            const Text(
              'Ingest status',
              style: TextStyle(fontWeight: FontWeight.bold),
            ),
            const SizedBox(height: 12),
            Wrap(
              spacing: 12,
              runSpacing: 12,
              children: [
                _StatusCount(
                  label: 'Pending',
                  value: status.pending,
                  color: kAccent,
                ),
                _StatusCount(
                  label: 'Processed',
                  value: status.processed,
                  color: kSuccess,
                ),
                _StatusCount(
                  label: 'Failed',
                  value: status.failed,
                  color: kDanger,
                ),
              ],
            ),
          ],
        ),
      ),
    );
  }
}

class _StatusCount extends StatelessWidget {
  const _StatusCount({
    required this.label,
    required this.value,
    required this.color,
  });

  final String label;
  final int value;
  final Color color;

  @override
  Widget build(BuildContext context) {
    return SizedBox(
      width: 104,
      child: Card(
        elevation: 0,
        color: color.withValues(alpha: 0.08),
        child: Padding(
          padding: const EdgeInsets.all(12),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Text(
                value.toString(),
                style: TextStyle(
                  fontWeight: FontWeight.bold,
                  fontSize: 22,
                  color: color,
                ),
              ),
              Text(
                label,
                style: const TextStyle(fontSize: 12, color: Colors.black54),
              ),
            ],
          ),
        ),
      ),
    );
  }
}

class _EventTile extends StatelessWidget {
  const _EventTile({required this.event, required this.onRetry});

  final SyncLogEntry event;
  final void Function(SyncLogEntry event) onRetry;

  Color get _statusColor {
    switch (event.status) {
      case 'processed':
        return kSuccess;
      case 'failed':
        return kDanger;
      default:
        return kAccent;
    }
  }

  @override
  Widget build(BuildContext context) {
    final failed = event.status == 'failed';
    return Card(
      color: failed ? kDanger.withValues(alpha: 0.04) : null,
      child: ListTile(
        isThreeLine: true,
        leading: Icon(
          failed ? Icons.error_outline : Icons.sync_alt,
          color: _statusColor,
        ),
        title: Row(
          children: [
            Expanded(
              child: Text(
                event.eventType,
                style: const TextStyle(fontWeight: FontWeight.bold),
              ),
            ),
            Chip(
              label: Text(
                event.status,
                style: const TextStyle(fontSize: 11, color: Colors.white),
              ),
              backgroundColor: _statusColor,
              visualDensity: VisualDensity.compact,
              padding: const EdgeInsets.symmetric(horizontal: 4),
            ),
          ],
        ),
        subtitle: Text(
          '${event.aggregateId}\n'
          '${event.occurredAt} · retries ${event.retryCount}'
          '${event.errorDetail != null ? '\n${event.errorDetail}' : ''}',
          style: const TextStyle(fontSize: 12),
        ),
        trailing: failed
            ? IconButton(
                icon: const Icon(Icons.refresh),
                tooltip: 'Retry event',
                onPressed: () => onRetry(event),
              )
            : null,
      ),
    );
  }
}
