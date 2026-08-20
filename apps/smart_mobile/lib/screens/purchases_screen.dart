import 'package:flutter/material.dart';

import '../core/auth_scope.dart';
import '../core/models.dart';
import '../theme.dart';

class PurchasesScreen extends StatefulWidget {
  const PurchasesScreen({super.key});

  @override
  State<PurchasesScreen> createState() => _PurchasesScreenState();
}

class _PurchasesScreenState extends State<PurchasesScreen> {
  late Future<List<Purchase>> _future;
  Map<String, Supplier> _suppliers = {};

  @override
  void initState() {
    super.initState();
    _future = AuthScope.read(context).api.getPurchases();
    _loadSuppliers();
  }

  Future<void> _loadSuppliers() async {
    final api = AuthScope.read(context).api;
    try {
      final suppliers = await api.getSuppliers();
      if (!mounted) return;
      setState(() {
        _suppliers = {for (final s in suppliers) s.id: s};
      });
    } catch (_) {}
  }

  void _reload() {
    setState(() => _future = AuthScope.read(context).api.getPurchases());
  }

  Future<void> _receive(Purchase purchase) async {
    final api = AuthScope.read(context).api;
    try {
      final res = await api.receivePurchase(purchase.id);
      if (!mounted) return;
      ScaffoldMessenger.of(context).showSnackBar(
        SnackBar(content: Text('${purchase.purchaseNo} received: ${res['items_received']} items')),
      );
      _reload();
    } catch (e) {
      if (!mounted) return;
      ScaffoldMessenger.of(context).showSnackBar(SnackBar(content: Text('Receive failed: $e')));
    }
  }

  @override
  Widget build(BuildContext context) {
    return FutureBuilder<List<Purchase>>(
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
                FilledButton(onPressed: _reload, child: const Text('Retry')),
              ],
            ),
          );
        }
        final purchases = snap.data!;
        if (purchases.isEmpty) {
          return const Center(child: Text('No purchase orders yet.'));
        }
        return RefreshIndicator(
          onRefresh: () async => _reload(),
          child: ListView.builder(
            padding: const EdgeInsets.all(8),
            itemCount: purchases.length,
            itemBuilder: (context, i) {
              final p = purchases[i];
              final supplier = _suppliers[p.supplierId];
              final received = p.status == 'RECEIVED';
              return Card(
                child: ListTile(
                  leading: Icon(received ? Icons.check_circle : Icons.pending,
                      color: received ? kSuccess : kAccent),
                  title: Text(p.purchaseNo),
                  subtitle: Text(
                    '${supplier?.name ?? p.supplierId}\n₹${p.grandTotal.toStringAsFixed(2)}  ·  ${p.status}',
                  ),
                  isThreeLine: true,
                  trailing: received
                      ? const Text('Received', style: TextStyle(color: kSuccess))
                      : FilledButton.tonal(
                          onPressed: () => _receive(p),
                          child: const Text('Receive'),
                        ),
                ),
              );
            },
          ),
        );
      },
    );
  }
}