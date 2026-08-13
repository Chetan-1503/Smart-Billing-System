import 'package:flutter/material.dart';
import '../models/product.dart';
import 'tspl_builder.dart';
import 'zpl_builder.dart';

class LabelPrinterDialog extends StatefulWidget {
  const LabelPrinterDialog({
    super.key,
    required this.products,
  });

  final List<Product> products;

  @override
  State<LabelPrinterDialog> createState() => _LabelPrinterDialogState();
}

class _LabelPrinterDialogState extends State<LabelPrinterDialog> {
  final Map<int, int> _printQuantities = {};
  String _protocol = 'ZPL'; // 'ZPL' or 'TSPL'
  String _storeName = 'Smart Retail Mart';

  @override
  void initState() {
    super.initState();
    // Default 1 copy for all products
    for (final p in widget.products) {
      _printQuantities[p.id] = 1;
    }
  }

  String _generateRawCode() {
    final entries = <MapEntry<Product, int>>[];
    for (final p in widget.products) {
      final qty = _printQuantities[p.id] ?? 0;
      if (qty > 0) {
        entries.add(MapEntry(p, qty));
      }
    }

    if (_protocol == 'ZPL') {
      return ZplBuilder.buildBatchLabels(items: entries, storeName: _storeName);
    } else {
      return TsplBuilder.buildBatchLabels(items: entries, storeName: _storeName);
    }
  }

  @override
  Widget build(BuildContext context) {
    final rawCode = _generateRawCode();

    return Dialog(
      shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(16)),
      child: Container(
        width: 680,
        padding: const EdgeInsets.all(24),
        child: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Row(
              mainAxisAlignment: MainAxisAlignment.spaceBetween,
              children: [
                const Row(
                  children: [
                    Icon(Icons.qr_code_2_outlined),
                    SizedBox(width: 8),
                    Text(
                      'Batch Barcode Label Generator',
                      style: TextStyle(fontWeight: FontWeight.bold, fontSize: 18),
                    ),
                  ],
                ),
                IconButton(
                  icon: const Icon(Icons.close),
                  onPressed: () => Navigator.of(context).pop(),
                ),
              ],
            ),
            const Divider(height: 20),

            // Settings Row
            Row(
              children: [
                const Text('Printer Language: '),
                SegmentedButton<String>(
                  segments: const [
                    ButtonSegment(value: 'ZPL', label: Text('Zebra (ZPL)')),
                    ButtonSegment(value: 'TSPL', label: Text('TSC (TSPL)')),
                  ],
                  selected: {_protocol},
                  onSelectionChanged: (set) => setState(() => _protocol = set.first),
                ),
              ],
            ),
            const SizedBox(height: 16),

            Row(
              children: [
                // Left: Product Selection List
                Expanded(
                  flex: 3,
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      Text('Select Label Quantities:',
                          style: Theme.of(context).textTheme.titleSmall),
                      const SizedBox(height: 8),
                      SizedBox(
                        height: 280,
                        child: ListView.builder(
                          itemCount: widget.products.length,
                          itemBuilder: (context, index) {
                            final p = widget.products[index];
                            final qty = _printQuantities[p.id] ?? 0;
                            return ListTile(
                              isDense: true,
                              title: Text(p.name),
                              subtitle: Text('SKU: ${p.sku} | Barcode: ${p.barcode}'),
                              trailing: Row(
                                mainAxisSize: MainAxisSize.min,
                                children: [
                                  IconButton(
                                    icon: const Icon(Icons.remove_circle_outline, size: 18),
                                    onPressed: () => setState(() {
                                      if (qty > 0) _printQuantities[p.id] = qty - 1;
                                    }),
                                  ),
                                  Text('$qty',
                                      style: const TextStyle(fontWeight: FontWeight.bold)),
                                  IconButton(
                                    icon: const Icon(Icons.add_circle_outline, size: 18),
                                    onPressed: () => setState(() {
                                      _printQuantities[p.id] = qty + 1;
                                    }),
                                  ),
                                ],
                              ),
                            );
                          },
                        ),
                      ),
                    ],
                  ),
                ),
                const SizedBox(width: 16),

                // Right: Generated Printer Code Preview
                Expanded(
                  flex: 3,
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      Text('Raw $_protocol Output Command:',
                          style: Theme.of(context).textTheme.titleSmall),
                      const SizedBox(height: 8),
                      Container(
                        height: 280,
                        padding: const EdgeInsets.all(12),
                        decoration: BoxDecoration(
                          color: Colors.grey.shade900,
                          borderRadius: BorderRadius.circular(8),
                        ),
                        child: SingleChildScrollView(
                          child: Text(
                            rawCode,
                            style: const TextStyle(
                              fontFamily: 'monospace',
                              fontSize: 12,
                              color: Colors.amberAccent,
                            ),
                          ),
                        ),
                      ),
                    ],
                  ),
                ),
              ],
            ),

            const SizedBox(height: 20),
            Row(
              mainAxisAlignment: MainAxisAlignment.end,
              children: [
                OutlinedButton(
                  onPressed: () => Navigator.of(context).pop(),
                  child: const Text('Cancel'),
                ),
                const SizedBox(width: 12),
                FilledButton.icon(
                  onPressed: () {
                    final totalStickers = _printQuantities.values.fold(0, (a, b) => a + b);
                    Navigator.of(context).pop();
                    ScaffoldMessenger.of(context).showSnackBar(
                      SnackBar(
                        content: Text(
                          'Dispatched $totalStickers barcode stickers ($_protocol format) to label printer!',
                        ),
                        backgroundColor: Colors.teal.shade700,
                      ),
                    );
                  },
                  icon: const Icon(Icons.print),
                  label: const Text('Print Label Batch'),
                ),
              ],
            ),
          ],
        ),
      ),
    );
  }
}
