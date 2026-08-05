import 'package:flutter/material.dart';

import 'data/billing_repository.dart';
import 'models/cart_item.dart';
import 'models/product.dart';

class BillingScreen extends StatefulWidget {
  const BillingScreen({super.key, required this.repository});

  final BillingRepository repository;

  @override
  State<BillingScreen> createState() => _BillingScreenState();
}

class _BillingScreenState extends State<BillingScreen> {
  late Future<List<Product>> _catalogFuture;
  final Map<int, CartItem> _cart = {};

  @override
  void initState() {
    super.initState();
    _catalogFuture = widget.repository.loadProducts();
  }

  void _addProduct(Product product) {
    setState(() {
      final existing = _cart[product.id];
      if (existing == null) {
        _cart[product.id] = CartItem(product: product, quantity: 1);
      } else {
        _cart[product.id] = existing.copyWith(quantity: existing.quantity + 1);
      }
    });
  }

  void _removeProduct(Product product) {
    setState(() {
      final existing = _cart[product.id];
      if (existing == null || existing.quantity <= 1) {
        _cart.remove(product.id);
      } else {
        _cart[product.id] = existing.copyWith(quantity: existing.quantity - 1);
      }
    });
  }

  Future<void> _completeSale() async {
    if (_cart.isEmpty) {
      return;
    }

    await widget.repository.saveSale(_cart.values.toList());
    setState(_cart.clear);
    if (!mounted) {
      return;
    }
    ScaffoldMessenger.of(context).showSnackBar(
      const SnackBar(content: Text('Sale saved locally and queued for sync.')),
    );
  }

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      appBar: AppBar(
        title: const Text('Smart Billing POS'),
        actions: [
          Center(
            child: Padding(
              padding: const EdgeInsets.symmetric(horizontal: 16),
              child: Text('Cart ${_cart.length} item(s)'),
            ),
          ),
        ],
      ),
      body: FutureBuilder<List<Product>>(
        future: _catalogFuture,
        builder: (context, snapshot) {
          if (!snapshot.hasData) {
            return const Center(child: CircularProgressIndicator());
          }

          final products = snapshot.data!;
          return LayoutBuilder(
            builder: (context, constraints) {
              return Row(
                children: [
                  Expanded(
                    flex: 3,
                    child: GridView.builder(
                      padding: const EdgeInsets.all(16),
                      gridDelegate: const SliverGridDelegateWithMaxCrossAxisExtent(
                        maxCrossAxisExtent: 240,
                        childAspectRatio: 1.35,
                        crossAxisSpacing: 12,
                        mainAxisSpacing: 12,
                      ),
                      itemCount: products.length,
                      itemBuilder: (context, index) {
                        final product = products[index];
                        return Card(
                          child: InkWell(
                            onTap: () => _addProduct(product),
                            child: Padding(
                              padding: const EdgeInsets.all(12),
                              child: Column(
                                crossAxisAlignment: CrossAxisAlignment.start,
                                mainAxisAlignment: MainAxisAlignment.spaceBetween,
                                children: [
                                  Text(product.name, style: Theme.of(context).textTheme.titleMedium),
                                  Text('SKU: ${product.sku}'),
                                  Text('MRP: ₹${product.price.toStringAsFixed(2)}'),
                                  const Spacer(),
                                  const Align(
                                    alignment: Alignment.bottomRight,
                                    child: Icon(Icons.add_shopping_cart_outlined),
                                  ),
                                ],
                              ),
                            ),
                          ),
                        );
                      },
                    ),
                  ),
                  SizedBox(
                    width: constraints.maxWidth < 900 ? 280 : 360,
                    child: Card(
                      margin: const EdgeInsets.all(16),
                      child: Padding(
                        padding: const EdgeInsets.all(16),
                        child: Column(
                          crossAxisAlignment: CrossAxisAlignment.start,
                          children: [
                            Text('Current Bill', style: Theme.of(context).textTheme.titleLarge),
                            const SizedBox(height: 12),
                            Expanded(
                              child: ListView(
                                children: _cart.values.map((item) {
                                  return ListTile(
                                    contentPadding: EdgeInsets.zero,
                                    title: Text(item.product.name),
                                    subtitle: Text('Qty ${item.quantity} x ₹${item.product.price.toStringAsFixed(2)}'),
                                    trailing: IconButton(
                                      onPressed: () => _removeProduct(item.product),
                                      icon: const Icon(Icons.remove_circle_outline),
                                    ),
                                  );
                                }).toList(),
                              ),
                            ),
                            const Divider(),
                            Text(
                              'Total: ₹${_cart.values.fold<double>(0, (sum, item) => sum + item.lineTotal).toStringAsFixed(2)}',
                              style: Theme.of(context).textTheme.headlineSmall,
                            ),
                            const SizedBox(height: 12),
                            SizedBox(
                              width: double.infinity,
                              child: FilledButton(
                                onPressed: _completeSale,
                                child: const Text('Complete Sale'),
                              ),
                            ),
                          ],
                        ),
                      ),
                    ),
                  ),
                ],
              );
            },
          );
        },
      ),
    );
  }
}