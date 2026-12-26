import 'package:flutter/material.dart';

import '../models/inventory_item.dart';
import '../models/warehouse_task.dart';
import '../state/warehouse_controller.dart';
import 'expiry_tracker_screen.dart';
import 'scan_barcode_sheet.dart';
import 'stock_audit_screen.dart';
import 'sync_diagnostics_screen.dart';

class HomeScreen extends StatefulWidget {
  const HomeScreen({super.key, required this.controller});

  final WarehouseController controller;

  @override
  State<HomeScreen> createState() => _HomeScreenState();
}

class _HomeScreenState extends State<HomeScreen> {
  final TextEditingController _barcodeController = TextEditingController();
  final TextEditingController _countController = TextEditingController(
    text: '1',
  );

  @override
  void dispose() {
    _barcodeController.dispose();
    _countController.dispose();
    super.dispose();
  }

  Future<void> _submitScan() async {
    final barcode = _barcodeController.text.trim();
    final qty = int.tryParse(_countController.text.trim()) ?? 1;

    if (barcode.isEmpty || qty <= 0) {
      ScaffoldMessenger.of(context).showSnackBar(
        const SnackBar(content: Text('Enter a valid barcode and quantity.')),
      );
      return;
    }

    await widget.controller.registerScan(barcode, qty);
    setState(() {
      _barcodeController.clear();
      _countController.text = '1';
    });
  }

  Future<void> _scanWithCamera() async {
    final scannedCode = await showModalBottomSheet<String>(
      context: context,
      isScrollControlled: true,
      builder: (context) => const ScanBarcodeSheet(),
    );

    if (scannedCode == null || scannedCode.isEmpty) {
      return;
    }

    _barcodeController.text = scannedCode;
    await _submitScan();
  }

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      appBar: AppBar(
        title: const Text('Mobile Warehouse Console'),
        actions: [
          IconButton(
            onPressed: () async {
              final messenger = ScaffoldMessenger.of(context);
              final ok = await widget.controller.refresh();
              messenger.showSnackBar(
                SnackBar(content: Text(ok ? 'Stock updated.' : 'Offline: showing the last saved stock.')),
              );
            },
            icon: const Icon(Icons.refresh),
            tooltip: 'Refresh stock',
          ),
        ],
      ),
      body: AnimatedBuilder(
        animation: widget.controller,
        builder: (context, _) {
          final inventory = widget.controller.inventory;
          final tasks = widget.controller.pendingTasks;
          final alerts = widget.controller.stockAlerts;

          return ListView(
            padding: const EdgeInsets.all(16),
            children: [
              _buildScanPanel(context),
              const SizedBox(height: 16),
              _buildSummary(context, inventory, tasks, alerts),
              const SizedBox(height: 16),
              Text(
                'Warehouse Modules',
                style: Theme.of(context).textTheme.titleLarge,
              ),
              const SizedBox(height: 8),
              Row(
                children: [
                  Expanded(
                    child: Card(
                      color: Theme.of(context).colorScheme.primaryContainer,
                      child: InkWell(
                        onTap: () {
                          Navigator.of(context).push(
                            MaterialPageRoute(
                              builder: (_) => StockAuditScreen(
                                controller: widget.controller,
                              ),
                            ),
                          );
                        },
                        child: const Padding(
                          padding: EdgeInsets.all(16),
                          child: Column(
                            crossAxisAlignment: CrossAxisAlignment.start,
                            children: [
                              Icon(Icons.inventory_sharp, size: 28),
                              SizedBox(height: 8),
                              Text(
                                'Physical Audit',
                                style: TextStyle(fontWeight: FontWeight.bold),
                              ),
                              Text(
                                'Scan & count shelf stock',
                                style: TextStyle(fontSize: 12),
                              ),
                            ],
                          ),
                        ),
                      ),
                    ),
                  ),
                  const SizedBox(width: 12),
                  Expanded(
                    child: Card(
                      color: Theme.of(context).colorScheme.secondaryContainer,
                      child: InkWell(
                        onTap: () {
                          Navigator.of(context).push(
                            MaterialPageRoute(
                              builder: (_) => ExpiryTrackerScreen(
                                controller: widget.controller,
                              ),
                            ),
                          );
                        },
                        child: const Padding(
                          padding: EdgeInsets.all(16),
                          child: Column(
                            crossAxisAlignment: CrossAxisAlignment.start,
                            children: [
                              Icon(Icons.event_busy, size: 28),
                              SizedBox(height: 8),
                              Text(
                                'Expiry Tracker',
                                style: TextStyle(fontWeight: FontWeight.bold),
                              ),
                              Text(
                                'Inspect batch expiration',
                                style: TextStyle(fontSize: 12),
                              ),
                            ],
                          ),
                        ),
                      ),
                    ),
                  ),
                ],
              ),
              const SizedBox(height: 12),
              Card(
                color: Theme.of(context).colorScheme.tertiaryContainer,
                child: InkWell(
                  onTap: () {
                    Navigator.of(context).push(
                      MaterialPageRoute(
                        builder: (_) => const SyncDiagnosticsScreen(),
                      ),
                    );
                  },
                  child: const Padding(
                    padding: EdgeInsets.all(16),
                    child: Row(
                      children: [
                        Icon(Icons.sync_alt, size: 28),
                        SizedBox(width: 16),
                        Expanded(
                          child: Column(
                            crossAxisAlignment: CrossAxisAlignment.start,
                            children: [
                              Text(
                                'Sync Diagnostics',
                                style: TextStyle(fontWeight: FontWeight.bold),
                              ),
                              Text(
                                'Inspect pending / processed / failed sync events & retry',
                                style: TextStyle(fontSize: 12),
                              ),
                            ],
                          ),
                        ),
                      ],
                    ),
                  ),
                ),
              ),
              const SizedBox(height: 16),
              Text(
                'Stock Alerts',
                style: Theme.of(context).textTheme.titleLarge,
              ),
              const SizedBox(height: 8),
              ...alerts.map((item) => _AlertCard(item: item)),
              const SizedBox(height: 16),
              Text('Inventory', style: Theme.of(context).textTheme.titleLarge),
              const SizedBox(height: 8),
              ...inventory
                  .map(
                    (item) => _InventoryCard(
                      item: item,
                      controller: widget.controller,
                    ),
                  ),
              const SizedBox(height: 16),
              Text(
                'Warehouse Tasks',
                style: Theme.of(context).textTheme.titleLarge,
              ),
              const SizedBox(height: 8),
              ...tasks.map((task) => _TaskCard(task: task)),
            ],
          );
        },
      ),
    );
  }

  Widget _buildScanPanel(BuildContext context) {
    return Card(
      elevation: 0,
      child: Padding(
        padding: const EdgeInsets.all(16),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Text('Barcode Scan', style: Theme.of(context).textTheme.titleLarge),
            const SizedBox(height: 8),
            TextField(
              controller: _barcodeController,
              decoration: const InputDecoration(
                labelText: 'Barcode or SKU',
                border: OutlineInputBorder(),
              ),
              textInputAction: TextInputAction.next,
            ),
            const SizedBox(height: 12),
            Row(
              children: [
                Expanded(
                  child: TextField(
                    controller: _countController,
                    decoration: const InputDecoration(
                      labelText: 'Quantity',
                      border: OutlineInputBorder(),
                    ),
                    keyboardType: TextInputType.number,
                  ),
                ),
                const SizedBox(width: 12),
                FilledButton.icon(
                  onPressed: _submitScan,
                  icon: const Icon(Icons.qr_code_scanner),
                  label: const Text('Record Scan'),
                ),
                const SizedBox(width: 8),
                OutlinedButton.icon(
                  onPressed: _scanWithCamera,
                  icon: const Icon(Icons.camera_alt_outlined),
                  label: const Text('Camera'),
                ),
              ],
            ),
          ],
        ),
      ),
    );
  }

  Widget _buildSummary(
    BuildContext context,
    List<InventoryItem> inventory,
    List<WarehouseTask> tasks,
    List<InventoryItem> alerts,
  ) {
    return Wrap(
      spacing: 12,
      runSpacing: 12,
      children: [
        _SummaryTile(label: 'SKUs', value: inventory.length.toString()),
        _SummaryTile(label: 'Alerts', value: alerts.length.toString()),
        _SummaryTile(label: 'Tasks', value: tasks.length.toString()),
      ],
    );
  }
}

class _SummaryTile extends StatelessWidget {
  const _SummaryTile({required this.label, required this.value});

  final String label;
  final String value;

  @override
  Widget build(BuildContext context) {
    return SizedBox(
      width: 120,
      child: Card(
        elevation: 0,
        child: Padding(
          padding: const EdgeInsets.all(16),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Text(label, style: Theme.of(context).textTheme.labelLarge),
              const SizedBox(height: 8),
              Text(value, style: Theme.of(context).textTheme.headlineMedium),
            ],
          ),
        ),
      ),
    );
  }
}

class _InventoryCard extends StatelessWidget {
  const _InventoryCard({required this.item, required this.controller});

  final InventoryItem item;
  final WarehouseController controller;

  @override
  Widget build(BuildContext context) {
    final lowStock = item.isLowStock;
    return Card(
      elevation: 0,
      child: ListTile(
        title: Text('${item.name} (${item.sku})'),
        subtitle: Text(
          'Batch ${item.batchNo} · Exp ${item.expiryLabel} · On hand ${item.onHandLabel}',
        ),
        trailing: FilledButton.tonal(
          onPressed: () async {
            await controller.adjustStock(item.sku, 1);
          },
          child: Text(lowStock ? 'Restock' : 'Add'),
        ),
      ),
    );
  }
}

class _AlertCard extends StatelessWidget {
  const _AlertCard({required this.item});

  final InventoryItem item;

  @override
  Widget build(BuildContext context) {
    return Card(
      color: Colors.orange.shade50,
      child: ListTile(
        leading: const Icon(Icons.warning_amber_rounded),
        title: Text(item.name),
        subtitle: Text(
          'Low stock: ${item.onHandLabel} / reorder at ${item.reorderPoint}',
        ),
      ),
    );
  }
}

class _TaskCard extends StatelessWidget {
  const _TaskCard({required this.task});

  final WarehouseTask task;

  @override
  Widget build(BuildContext context) {
    return Card(
      elevation: 0,
      child: ListTile(
        leading: Icon(task.icon),
        title: Text(task.title),
        subtitle: Text(task.description),
      ),
    );
  }
}
