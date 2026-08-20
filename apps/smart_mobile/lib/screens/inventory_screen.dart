import 'package:flutter/material.dart';

import '../core/auth_scope.dart';
import '../core/models.dart';
import '../theme.dart';

class InventoryScreen extends StatefulWidget {
  const InventoryScreen({super.key});

  @override
  State<InventoryScreen> createState() => _InventoryScreenState();
}

class _InventoryScreenState extends State<InventoryScreen> {
  late Future<List<InventoryRow>> _future;

  @override
  void initState() {
    super.initState();
    _future = AuthScope.read(context).api.getInventory();
  }

  void _refresh() {
    final f = AuthScope.read(context).api.getInventory();
    setState(() => _future = f);
  }

  Future<void> _adjust(InventoryRow row) async {
    final qtyCtrl = TextEditingController();
    final reasonCtrl = TextEditingController(text: 'COUNT_DIFFERENCE');
    final result = await showModalBottomSheet<_AdjustResult>(
      context: context,
      isScrollControlled: true,
      builder: (ctx) => Padding(
        padding: EdgeInsets.only(
          left: 16, right: 16, top: 16,
          bottom: MediaQuery.of(ctx).viewInsets.bottom + 16,
        ),
        child: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Text('Adjust stock — ${row.name}', style: const TextStyle(fontSize: 16, fontWeight: FontWeight.bold)),
            const SizedBox(height: 4),
            Text('Current: ${row.stockQuantity} · min ${row.minStockLevel}',
                style: const TextStyle(color: Colors.black54)),
            const SizedBox(height: 12),
            TextField(
              controller: qtyCtrl,
              keyboardType: TextInputType.number,
              decoration: const InputDecoration(
                labelText: 'Adjustment qty (+ add / − remove)',
                prefixIcon: Icon(Icons.exposure),
              ),
            ),
            const SizedBox(height: 12),
            TextField(
              controller: reasonCtrl,
              decoration: const InputDecoration(labelText: 'Reason', prefixIcon: Icon(Icons.notes)),
            ),
            const SizedBox(height: 16),
            SizedBox(
              width: double.infinity,
              child: FilledButton(
                onPressed: () {
                  final qty = int.tryParse(qtyCtrl.text.trim());
                  if (qty == null || qty == 0) return;
                  Navigator.pop(ctx, _AdjustResult(qty: qty, reason: reasonCtrl.text.trim()));
                },
                child: const Text('Apply adjustment'),
              ),
            ),
          ],
        ),
      ),
    );

    if (result == null) return;
    if (!mounted) return;
    final api = AuthScope.of(context).api;
    try {
      final res = await api.adjustStock(
        row.productId,
        result.qty,
        result.reason.isEmpty ? 'OTHER' : result.reason,
        AuthScope.of(context).username ?? 'mobile',
      );
      if (!mounted) return;
      ScaffoldMessenger.of(context).showSnackBar(
        SnackBar(content: Text('Stock updated: ${res.quantityBefore} → ${res.quantityAfter}')),
      );
      _refresh();
    } catch (e) {
      if (!mounted) return;
      ScaffoldMessenger.of(context).showSnackBar(SnackBar(content: Text('Adjustment failed: $e')));
    }
  }

  @override
  Widget build(BuildContext context) {
    return FutureBuilder<List<InventoryRow>>(
      future: _future,
      builder: (context, snap) {
        if (snap.connectionState == ConnectionState.waiting) {
          return const Center(child: CircularProgressIndicator());
        }
        if (snap.hasError) {
          return Center(
            child: Column(
              mainAxisSize: MainAxisSize.min,
              children: [
                Text(snap.error.toString(), textAlign: TextAlign.center),
                const SizedBox(height: 8),
                FilledButton(onPressed: _refresh, child: const Text('Retry')),
              ],
            ),
          );
        }
        final rows = snap.data!;
        final low = rows.where((r) => r.stockStatus != 'IN_STOCK').toList();
        return RefreshIndicator(
          onRefresh: () async => _refresh(),
          child: ListView(
            padding: const EdgeInsets.all(8),
            children: [
              if (low.isNotEmpty) ...[
                Padding(
                  padding: const EdgeInsets.fromLTRB(8, 4, 8, 4),
                  child: Text('LOW / OUT OF STOCK (${low.length})',
                      style: const TextStyle(fontWeight: FontWeight.bold, color: kDanger)),
                ),
                ...low.map((r) => _InventoryTile(row: r, onAdjust: _adjust, highlight: true)),
                const Divider(height: 24),
                Padding(
                  padding: const EdgeInsets.fromLTRB(8, 4, 8, 4),
                  child: Text('ALL PRODUCTS',
                      style: const TextStyle(fontWeight: FontWeight.bold, color: Colors.black54)),
                ),
              ],
              ...rows.map((r) => _InventoryTile(row: r, onAdjust: _adjust, highlight: false)),
            ],
          ),
        );
      },
    );
  }
}

class _InventoryTile extends StatelessWidget {
  final InventoryRow row;
  final void Function(InventoryRow) onAdjust;
  final bool highlight;

  const _InventoryTile({required this.row, required this.onAdjust, required this.highlight});

  @override
  Widget build(BuildContext context) {
    final isLow = row.stockStatus != 'IN_STOCK';
    return Card(
      color: highlight ? const Color(0xFFFFF3F0) : null,
      child: ListTile(
        leading: Icon(isLow ? Icons.warning_amber : Icons.inventory_2_outlined,
            color: isLow ? kDanger : kPrimary),
        title: Text(row.name),
        subtitle: Text('${row.sku}  ·  min ${row.minStockLevel}'),
        trailing: Row(
          mainAxisSize: MainAxisSize.min,
          children: [
            Text('${row.stockQuantity}',
                style: TextStyle(
                    fontSize: 18, fontWeight: FontWeight.bold, color: isLow ? kDanger : Colors.black87)),
            const SizedBox(width: 4),
            IconButton(
              icon: const Icon(Icons.tune),
              tooltip: 'Adjust stock',
              onPressed: () => onAdjust(row),
            ),
          ],
        ),
      ),
    );
  }
}

class _AdjustResult {
  final int qty;
  final String reason;
  _AdjustResult({required this.qty, required this.reason});
}