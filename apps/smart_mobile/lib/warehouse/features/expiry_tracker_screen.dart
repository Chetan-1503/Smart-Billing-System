import 'dart:convert';

import 'package:flutter/material.dart';
import 'package:http/http.dart' as http;

import '../../core/api_client.dart';
import '../../theme.dart';
import '../models/batch_lane.dart';
import '../services/mobile_auth.dart';
import '../state/warehouse_controller.dart';

class ExpiryTrackerScreen extends StatefulWidget {
  const ExpiryTrackerScreen({super.key, required this.controller});

  final WarehouseController controller;

  @override
  State<ExpiryTrackerScreen> createState() => _ExpiryTrackerScreenState();
}

class _ExpiryTrackerScreenState extends State<ExpiryTrackerScreen> {
  bool _loading = true;
  Object? _error;
  List<BatchLane> _lanes = const [];

  @override
  void initState() {
    super.initState();
    _load();
  }

  Future<void> _load() async {
    setState(() {
      _loading = true;
      _error = null;
    });
    try {
      final ok = await MobileAuth.ensureLoggedIn();
      if (!ok) {
        throw StateError('Not authenticated');
      }
      final headers = MobileAuth.authHeaders();
      final res = await http.get(
        Uri.parse('${ApiClient.baseUrl}/reports/batches?limit=200'),
        headers: headers,
      );
      if (res.statusCode < 200 || res.statusCode >= 300) {
        throw StateError('GET /reports/batches → HTTP ${res.statusCode}');
      }
      final body =
          jsonDecode(utf8.decode(res.bodyBytes)) as Map<String, dynamic>;
      final data = body['data'] as List<dynamic>? ?? const [];
      if (!mounted) {
        return;
      }
      setState(() {
        _loading = false;
        _lanes = data
            .whereType<Map<String, dynamic>>()
            .map(BatchLane.fromJson)
            .toList(growable: false);
      });
    } catch (e) {
      // Offline or server error — fall back to the local expiry data so the
      // tracker keeps working with cached stock.
      if (!mounted) {
        return;
      }
      setState(() {
        _loading = false;
        _error = e;
      });
    }
  }

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      appBar: AppBar(title: const Text('Batch Expiry Inspector')),
      body: _buildBody(context),
    );
  }

  Widget _buildBody(BuildContext context) {
    if (_loading) {
      return const Center(child: CircularProgressIndicator());
    }
    if (_error != null || _lanes.isEmpty) {
      // Keep the offline/local expiry view working as the fallback. It lists
      // the local inventory; when online but there are simply no batch lanes,
      // the same local data is still shown as a fallback.
      return _buildLocalFallback(context);
    }
    return RefreshIndicator(
      onRefresh: _load,
      child: ListView.builder(
        padding: const EdgeInsets.all(16),
        itemCount: _lanes.length,
        itemBuilder: (context, index) => _BatchTile(lane: _lanes[index]),
      ),
    );
  }

  Widget _buildLocalFallback(BuildContext context) {
    return RefreshIndicator(
      onRefresh: _load,
      child: ListView.builder(
        padding: const EdgeInsets.all(16),
        itemCount: widget.controller.inventory.length,
        itemBuilder: (context, index) {
          final item = widget.controller.inventory[index];
          return Card(
            elevation: 0,
            margin: const EdgeInsets.only(bottom: 12),
            child: ListTile(
              leading: const CircleAvatar(
                backgroundColor: Colors.redAccent,
                child: Icon(Icons.event_busy, color: Colors.white, size: 20),
              ),
              title: Text(
                item.name,
                style: const TextStyle(fontWeight: FontWeight.bold),
              ),
              subtitle: Text(
                'SKU: ${item.sku} | Batch: ${item.batchNo}\nExpiry Date: ${item.expiryLabel} | Location: ${item.shelfLocation}',
              ),
              trailing: Chip(
                avatar: const Icon(Icons.inventory_2_outlined, size: 16),
                label: Text('${item.onHand} units'),
              ),
            ),
          );
        },
      ),
    );
  }
}

class _BatchTile extends StatelessWidget {
  const _BatchTile({required this.lane});

  final BatchLane lane;

  Color get _statusColor {
    if (lane.isExpired) return kDanger;
    if (lane.isExpiringSoon) return kAccent;
    if (lane.isEmpty) return Colors.grey;
    return kSuccess;
  }

  @override
  Widget build(BuildContext context) {
    final expiryLabel = lane.expiryDate ?? 'No expiry';
    final daysLabel = lane.daysToExpiry != null
        ? (lane.daysToExpiry! < 0
              ? '${lane.daysToExpiry} days (expired)'
              : '${lane.daysToExpiry} days left')
        : null;

    return Card(
      elevation: 0,
      margin: const EdgeInsets.only(bottom: 12),
      color: lane.isExpiringSoon || lane.isExpired
          ? Colors.amber.shade50
          : null,
      child: ListTile(
        isThreeLine: true,
        leading: CircleAvatar(
          backgroundColor: _statusColor,
          child: const Icon(Icons.event_busy, color: Colors.white, size: 20),
        ),
        title: Text(
          lane.productName,
          style: const TextStyle(fontWeight: FontWeight.bold),
        ),
        subtitle: Text(
          'SKU: ${lane.sku} | Batch: ${lane.batchNo}\n'
          'Expiry: $expiryLabel${daysLabel != null ? ' · $daysLabel' : ''}',
          style: const TextStyle(fontSize: 12),
        ),
        trailing: Column(
          mainAxisAlignment: MainAxisAlignment.center,
          crossAxisAlignment: CrossAxisAlignment.end,
          children: [
            Chip(
              label: Text(
                _formatQty(lane.quantityOnHand),
                style: const TextStyle(fontSize: 11),
              ),
              visualDensity: VisualDensity.compact,
            ),
            const SizedBox(height: 4),
            Chip(
              avatar: const Icon(Icons.circle, size: 10, color: Colors.white),
              label: Text(
                lane.batchStatus,
                style: const TextStyle(fontSize: 10, color: Colors.white),
              ),
              backgroundColor: _statusColor,
              visualDensity: VisualDensity.compact,
              padding: const EdgeInsets.symmetric(horizontal: 4),
            ),
          ],
        ),
      ),
    );
  }

  String _formatQty(double qty) {
    return qty == qty.roundToDouble()
        ? qty.toStringAsFixed(0)
        : qty.toStringAsFixed(2);
  }
}
