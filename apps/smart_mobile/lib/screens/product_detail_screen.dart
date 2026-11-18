import 'package:flutter/material.dart';

import '../core/models.dart';
import '../theme.dart';

class ProductDetailScreen extends StatelessWidget {
  final Product product;

  const ProductDetailScreen({super.key, required this.product});

  @override
  Widget build(BuildContext context) {
    final low = product.stockQuantity <= 0;
    return Scaffold(
      appBar: AppBar(title: Text(product.sku)),
      body: ListView(
        padding: const EdgeInsets.all(16),
        children: [
          Card(
            child: Padding(
              padding: const EdgeInsets.all(16),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Text(
                    product.name,
                    style: const TextStyle(
                      fontSize: 20,
                      fontWeight: FontWeight.bold,
                    ),
                  ),
                  const SizedBox(height: 4),
                  Text(
                    product.sku,
                    style: const TextStyle(color: Colors.black54),
                  ),
                  if (product.barcode != null) ...[
                    const SizedBox(height: 4),
                    Text(
                      'Barcode: ${product.barcode}',
                      style: const TextStyle(color: Colors.black54),
                    ),
                  ],
                  const SizedBox(height: 16),
                  Row(
                    children: [
                      _InfoChip(
                        label: 'Selling',
                        value: '₹${product.sellingPrice.toStringAsFixed(2)}',
                        color: kPrimary,
                      ),
                      const SizedBox(width: 8),
                      _InfoChip(
                        label: 'MRP',
                        value: '₹${product.mrp.toStringAsFixed(2)}',
                        color: kAccent,
                      ),
                      const SizedBox(width: 8),
                      _InfoChip(
                        label: 'GST',
                        value: '${product.gstRate.toStringAsFixed(0)}%',
                        color: Colors.blueGrey,
                      ),
                    ],
                  ),
                ],
              ),
            ),
          ),
          const SizedBox(height: 12),
          Card(
            child: ListTile(
              leading: Icon(
                low ? Icons.error_outline : Icons.check_circle_outline,
                color: low ? kDanger : kSuccess,
              ),
              title: const Text('Stock'),
              trailing: Text(
                '${product.stockQuantity} units',
                style: TextStyle(
                  fontSize: 18,
                  fontWeight: FontWeight.bold,
                  color: low ? kDanger : kSuccess,
                ),
              ),
            ),
          ),
          const SizedBox(height: 12),
          Card(
            child: ListTile(
              leading: Icon(
                product.isWeighted
                    ? Icons.scale_outlined
                    : Icons.category_outlined,
              ),
              title: const Text('Selling unit'),
              trailing: Text(
                product.isWeighted
                    ? 'Weighted · precision ${product.quantityPrecision}'
                    : 'Unit',
              ),
            ),
          ),
          const SizedBox(height: 12),
          Card(
            child: ListTile(
              leading: const Icon(Icons.savings_outlined),
              title: const Text('Cost price'),
              trailing: Text('₹${product.costPrice.toStringAsFixed(2)}'),
            ),
          ),
          const SizedBox(height: 12),
          Card(
            child: ListTile(
              leading: const Icon(Icons.badge_outlined),
              title: const Text('Status'),
              trailing: Text(product.isActive ? 'Active' : 'Inactive'),
            ),
          ),
        ],
      ),
    );
  }
}

class _InfoChip extends StatelessWidget {
  final String label;
  final String value;
  final Color color;

  const _InfoChip({
    required this.label,
    required this.value,
    required this.color,
  });

  @override
  Widget build(BuildContext context) {
    return Expanded(
      child: Container(
        padding: const EdgeInsets.symmetric(vertical: 10),
        decoration: BoxDecoration(
          color: color.withValues(alpha: 0.1),
          borderRadius: BorderRadius.circular(8),
        ),
        child: Column(
          children: [
            Text(value, style: const TextStyle(fontWeight: FontWeight.bold)),
            Text(
              label,
              style: const TextStyle(fontSize: 11, color: Colors.black54),
            ),
          ],
        ),
      ),
    );
  }
}
