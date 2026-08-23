import 'package:flutter/material.dart';

import '../models/inventory_item.dart';
import '../state/warehouse_controller.dart';
import 'scan_barcode_sheet.dart';

class StockAuditScreen extends StatefulWidget {
  const StockAuditScreen({super.key, required this.controller});

  final WarehouseController controller;

  @override
  State<StockAuditScreen> createState() => _StockAuditScreenState();
}

class _StockAuditScreenState extends State<StockAuditScreen> {
  String _selectedLocation = 'Aisle 1 - Shelf A';
  final Map<String, int> _physicalCounts = {};

  void _recordCount(String sku, int delta) {
    setState(() {
      final current = _physicalCounts[sku] ?? 0;
      final newCount = (current + delta).clamp(0, 9999);
      _physicalCounts[sku] = newCount;
    });
  }

  Future<void> _scanBarcodeForAudit() async {
    final code = await showModalBottomSheet<String>(
      context: context,
      isScrollControlled: true,
      builder: (context) => const ScanBarcodeSheet(),
    );

    if (code == null || code.isEmpty) return;

    // Find matching item in inventory
    final item = widget.controller.inventory.firstWhere(
      (i) => i.sku.toLowerCase() == code.toLowerCase(),
      orElse: () => InventoryItem(
        sku: code,
        name: 'Scanned Item ($code)',
        batchNo: 'BATCH-AUDIT',
        expiryLabel: 'N/A',
        onHand: 0,
        reorderPoint: 5,
      ),
    );

    _recordCount(item.sku, 1);

    if (!mounted) return;
    ScaffoldMessenger.of(context).showSnackBar(
      SnackBar(
        content: Text('Audited: ${item.name} (+1 count)'),
        duration: const Duration(seconds: 1),
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    final itemsAtLocation = widget.controller.inventory
        .where((i) => i.shelfLocation == _selectedLocation)
        .toList();

    return Scaffold(
      appBar: AppBar(
        title: const Text('Physical Stock Audit'),
      ),
      body: Column(
        children: [
          // Shelf Location Selector Header
          Container(
            padding: const EdgeInsets.all(16),
            color: Theme.of(context).colorScheme.surfaceContainerHighest,
            child: Row(
              children: [
                const Icon(Icons.location_on_outlined),
                const SizedBox(width: 8),
                const Text('Audit Location: ', style: TextStyle(fontWeight: FontWeight.bold)),
                Expanded(
                  child: DropdownButton<String>(
                    value: _selectedLocation,
                    isExpanded: true,
                    underline: const SizedBox(),
                    items: const [
                      DropdownMenuItem(
                        value: 'Aisle 1 - Shelf A',
                        child: Text('Aisle 1 - Shelf A (Dairy & Fresh)'),
                      ),
                      DropdownMenuItem(
                        value: 'Aisle 2 - Shelf B',
                        child: Text('Aisle 2 - Shelf B (Grains & Pulses)'),
                      ),
                      DropdownMenuItem(
                        value: 'Aisle 3 - Shelf C',
                        child: Text('Aisle 3 - Shelf C (Personal Care)'),
                      ),
                    ],
                    onChanged: (val) {
                      if (val != null) setState(() => _selectedLocation = val);
                    },
                  ),
                ),
              ],
            ),
          ),

          // Audit Items List
          Expanded(
            child: ListView.separated(
              padding: const EdgeInsets.all(16),
              itemCount: itemsAtLocation.isEmpty
                  ? widget.controller.inventory.length
                  : itemsAtLocation.length,
              separatorBuilder: (_, __) => const Divider(),
              itemBuilder: (context, index) {
                final list = itemsAtLocation.isEmpty
                    ? widget.controller.inventory
                    : itemsAtLocation;
                final item = list[index];
                final physicalCount = _physicalCounts[item.sku] ?? item.onHand;
                final variance = physicalCount - item.onHand;

                return Card(
                  elevation: 0,
                  color: variance != 0 ? Colors.amber.shade50 : null,
                  child: Padding(
                    padding: const EdgeInsets.all(12),
                    child: Row(
                      children: [
                        Expanded(
                          child: Column(
                            crossAxisAlignment: CrossAxisAlignment.start,
                            children: [
                              Text(item.name,
                                  style: const TextStyle(
                                      fontWeight: FontWeight.bold, fontSize: 16)),
                              Text('SKU: ${item.sku} | Batch: ${item.batchNo}',
                                  style: const TextStyle(fontSize: 12, color: Colors.grey)),
                              const SizedBox(height: 4),
                              Text(
                                'System On-Hand: ${item.onHand} | Audited: $physicalCount',
                                style: const TextStyle(fontSize: 13),
                              ),
                              if (variance != 0)
                                Text(
                                  'Variance: ${variance > 0 ? "+$variance" : "$variance"} units',
                                  style: TextStyle(
                                    fontSize: 13,
                                    fontWeight: FontWeight.bold,
                                    color: variance < 0 ? Colors.red : Colors.green,
                                  ),
                                ),
                            ],
                          ),
                        ),
                        Row(
                          children: [
                            IconButton(
                              icon: const Icon(Icons.remove_circle_outline),
                              onPressed: () => _recordCount(item.sku, -1),
                            ),
                            Text('$physicalCount',
                                style: const TextStyle(
                                    fontWeight: FontWeight.bold, fontSize: 16)),
                            IconButton(
                              icon: const Icon(Icons.add_circle_outline),
                              onPressed: () => _recordCount(item.sku, 1),
                            ),
                          ],
                        ),
                      ],
                    ),
                  ),
                );
              },
            ),
          ),
        ],
      ),
      floatingActionButton: FloatingActionButton.extended(
        onPressed: _scanBarcodeForAudit,
        icon: const Icon(Icons.qr_code_scanner),
        label: const Text('Scan Item'),
      ),
    );
  }
}
