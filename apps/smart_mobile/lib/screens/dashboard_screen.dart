import 'package:flutter/material.dart';

import '../core/auth_scope.dart';
import '../core/models.dart';
import '../theme.dart';

class DashboardScreen extends StatefulWidget {
  const DashboardScreen({super.key});

  @override
  State<DashboardScreen> createState() => _DashboardScreenState();
}

class _DashboardScreenState extends State<DashboardScreen> {
  late Future<_DashboardData> _future;

  @override
  void initState() {
    super.initState();
    _future = _load();
  }

  Future<_DashboardData> _load() async {
    final api = AuthScope.read(context).api;
    final sales = await api.getSalesReport();
    final products = await api.getProducts();
    final inventory = await api.getInventory();
    final lowStock = inventory.where((r) => r.stockStatus != 'IN_STOCK').toList();
    final today = DateTime.now();
    final todayRows = sales.where((r) {
      try {
        final d = DateTime.parse(r.saleDate);
        return d.year == today.year && d.month == today.month && d.day == today.day;
      } catch (_) {
        return false;
      }
    }).toList();
    return _DashboardData(
      sales: sales,
      todayRevenue: todayRows.fold(0.0, (a, r) => a + r.totalRevenue),
      todayBills: todayRows.fold(0, (a, r) => a + r.totalBills),
      productCount: products.length,
      lowStock: lowStock,
    );
  }

  Future<void> _refresh() async {
    final f = _load();
    setState(() => _future = f);
    await f;
  }

  @override
  Widget build(BuildContext context) {
    return FutureBuilder<_DashboardData>(
      future: _future,
      builder: (context, snap) {
        if (snap.connectionState == ConnectionState.waiting) {
          return const Center(child: CircularProgressIndicator());
        }
        if (snap.hasError) {
          return _ErrorView(error: snap.error.toString(), onRetry: _refresh);
        }
        final data = snap.data!;
        final today = data.sales.isNotEmpty ? data.sales.first : null;
        return RefreshIndicator(
          onRefresh: _refresh,
          child: ListView(
            padding: const EdgeInsets.all(16),
            children: [
              Row(
                children: [
                  _MetricCard(
                    label: 'Today Revenue',
                    value: '₹${data.todayRevenue.toStringAsFixed(0)}',
                    icon: Icons.currency_rupee,
                    color: kSuccess,
                  ),
                  const SizedBox(width: 12),
                  _MetricCard(
                    label: 'Today Bills',
                    value: '${data.todayBills}',
                    icon: Icons.receipt_long,
                    color: kPrimary,
                  ),
                ],
              ),
              const SizedBox(height: 12),
              Row(
                children: [
                  _MetricCard(
                    label: 'Products',
                    value: '${data.productCount}',
                    icon: Icons.shopping_bag,
                    color: kAccent,
                  ),
                  const SizedBox(width: 12),
                  _MetricCard(
                    label: 'Low Stock',
                    value: '${data.lowStock.length}',
                    icon: Icons.warning_amber,
                    color: kDanger,
                  ),
                ],
              ),
              const SizedBox(height: 20),
              const Text('Low stock alerts', style: TextStyle(fontSize: 16, fontWeight: FontWeight.bold)),
              const SizedBox(height: 8),
              if (data.lowStock.isEmpty)
                const Card(child: Padding(padding: EdgeInsets.all(16), child: Text('All products in stock.')))
              else
                ...data.lowStock.take(5).map(
                      (r) => Card(
                        child: ListTile(
                          leading: const Icon(Icons.warning_amber, color: kDanger),
                          title: Text(r.name),
                          subtitle: Text('${r.stockQuantity} left (min ${r.minStockLevel})'),
                          trailing: Chip(
                            label: Text(r.stockStatus == 'OUT_OF_STOCK' ? 'OUT' : 'LOW',
                                style: const TextStyle(color: Colors.white, fontSize: 11)),
                            backgroundColor: kDanger,
                          ),
                        ),
                      ),
                    ),
              if (today != null) ...[
                const SizedBox(height: 20),
                const Text('Recent days', style: TextStyle(fontSize: 16, fontWeight: FontWeight.bold)),
                const SizedBox(height: 8),
                ...data.sales.take(7).map(
                      (r) => ListTile(
                        dense: true,
                        title: Text(r.saleDate),
                        trailing: Text('₹${r.totalRevenue.toStringAsFixed(0)}  ·  ${r.totalBills} bills'),
                      ),
                    ),
              ],
            ],
          ),
        );
      },
    );
  }
}

class _DashboardData {
  final List<SalesReportRow> sales;
  final double todayRevenue;
  final int todayBills;
  final int productCount;
  final List<InventoryRow> lowStock;

  _DashboardData({
    required this.sales,
    required this.todayRevenue,
    required this.todayBills,
    required this.productCount,
    required this.lowStock,
  });
}

class _MetricCard extends StatelessWidget {
  final String label;
  final String value;
  final IconData icon;
  final Color color;

  const _MetricCard({
    required this.label,
    required this.value,
    required this.icon,
    required this.color,
  });

  @override
  Widget build(BuildContext context) {
    return Expanded(
      child: Card(
        child: Padding(
          padding: const EdgeInsets.all(14),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Icon(icon, color: color, size: 26),
              const SizedBox(height: 8),
              Text(value, style: const TextStyle(fontSize: 22, fontWeight: FontWeight.bold)),
              Text(label, style: const TextStyle(color: Colors.black54, fontSize: 12)),
            ],
          ),
        ),
      ),
    );
  }
}

class _ErrorView extends StatelessWidget {
  final String error;
  final VoidCallback onRetry;

  const _ErrorView({required this.error, required this.onRetry});

  @override
  Widget build(BuildContext context) {
    return Center(
      child: Padding(
        padding: const EdgeInsets.all(24),
        child: Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            const Icon(Icons.cloud_off, size: 48, color: Colors.grey),
            const SizedBox(height: 12),
            Text(error, textAlign: TextAlign.center),
            const SizedBox(height: 12),
            FilledButton(onPressed: onRetry, child: const Text('Retry')),
          ],
        ),
      ),
    );
  }
}