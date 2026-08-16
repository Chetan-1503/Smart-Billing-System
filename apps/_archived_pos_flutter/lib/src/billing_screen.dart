import 'package:flutter/material.dart';

import 'data/billing_repository.dart';
import 'models/cart_item.dart';
import 'models/held_bill.dart';
import 'models/payment_split.dart';
import 'models/product.dart';
import 'printing/label_printer_dialog.dart';
import 'printing/receipt_preview_dialog.dart';
import 'widgets/barcode_listener.dart';
import 'widgets/held_bills_dialog.dart';
import 'widgets/split_payment_dialog.dart';

class BillingScreen extends StatefulWidget {
  const BillingScreen({super.key, required this.repository});

  final BillingRepository repository;

  @override
  State<BillingScreen> createState() => _BillingScreenState();
}

class _BillingScreenState extends State<BillingScreen> {
  late Future<List<Product>> _catalogFuture;
  final Map<int, CartItem> _cart = {};
  final TextEditingController _searchController = TextEditingController();
  List<HeldBill> _heldBills = [];
  String _searchQuery = '';

  @override
  void initState() {
    super.initState();
    _refreshCatalog();
    _loadHeldBills();
  }

  void _refreshCatalog() {
    _catalogFuture = widget.repository.loadProducts();
  }

  Future<void> _loadHeldBills() async {
    final bills = await widget.repository.loadHeldBills();
    if (!mounted) return;
    setState(() => _heldBills = bills);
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

  Future<void> _handleBarcodeScan(String code) async {
    final product = await widget.repository.findProductByBarcode(code);
    if (!mounted) return;

    if (product != null) {
      _addProduct(product);
      ScaffoldMessenger.of(context).showSnackBar(
        SnackBar(
          content: Text('Scanned: ${product.name} (₹${product.price})'),
          duration: const Duration(seconds: 1),
          backgroundColor: Colors.teal.shade700,
        ),
      );
    } else {
      ScaffoldMessenger.of(context).showSnackBar(
        SnackBar(
          content: Text('Product not found for barcode: $code'),
          duration: const Duration(seconds: 2),
          backgroundColor: Colors.redAccent,
        ),
      );
    }
  }

  Future<void> _holdCurrentBill() async {
    if (_cart.isEmpty) return;

    final nameController = TextEditingController(text: 'Customer ${_heldBills.length + 1}');
    final refName = await showDialog<String>(
      context: context,
      builder: (context) => AlertDialog(
        title: const Text('Hold Active Bill'),
        content: TextField(
          controller: nameController,
          autofocus: true,
          decoration: const InputDecoration(
            labelText: 'Reference Tag / Customer Name',
            border: OutlineInputBorder(),
          ),
        ),
        actions: [
          TextButton(
            onPressed: () => Navigator.of(context).pop(),
            child: const Text('Cancel'),
          ),
          FilledButton(
            onPressed: () => Navigator.of(context).pop(nameController.text.trim()),
            child: const Text('Park Bill'),
          ),
        ],
      ),
    );

    if (refName == null || refName.isEmpty) return;

    await widget.repository.holdBill(refName, _cart.values.toList());
    setState(_cart.clear);
    await _loadHeldBills();

    if (!mounted) return;
    ScaffoldMessenger.of(context).showSnackBar(
      SnackBar(content: Text('Bill parked under "$refName"')),
    );
  }

  Future<void> _showHeldBillsDialog() async {
    await showDialog(
      context: context,
      builder: (context) => HeldBillsDialog(
        heldBills: _heldBills,
        onRestore: (bill) async {
          setState(() {
            _cart.clear();
            for (final item in bill.items) {
              _cart[item.product.id] = item;
            }
          });
          await widget.repository.deleteHeldBill(bill.id);
          await _loadHeldBills();
          if (!mounted) return;
          ScaffoldMessenger.of(context).showSnackBar(
            SnackBar(content: Text('Restored bill "${bill.referenceName}"')),
          );
        },
        onDelete: (bill) async {
          await widget.repository.deleteHeldBill(bill.id);
          await _loadHeldBills();
        },
      ),
    );
  }

  Future<void> _completeSale() async {
    if (_cart.isEmpty) return;

    final grandTotal = _cart.values.fold(0.0, (sum, i) => sum + i.lineTotal);

    final checkoutData = await showDialog<Map<String, dynamic>>(
      context: context,
      barrierDismissible: false,
      builder: (context) => SplitPaymentDialog(grandTotal: grandTotal),
    );

    if (checkoutData == null) return;

    final split = checkoutData['payment_split'] as PaymentSplit;
    final customerName = checkoutData['customer_name'] as String?;
    final customerPhone = checkoutData['customer_phone'] as String?;

    final soldItems = _cart.values.toList();

    final saleId = await widget.repository.saveSale(
      items: soldItems,
      paymentSplit: split,
      customerName: customerName,
      customerPhone: customerPhone,
    );

    setState(_cart.clear);
    if (!mounted) return;

    // Show thermal receipt preview dialog
    await showDialog(
      context: context,
      builder: (context) => ReceiptPreviewDialog(
        billNo: 'INV-$saleId',
        items: soldItems,
        paymentSplit: split,
        customerName: customerName,
        customerPhone: customerPhone,
      ),
    );
  }

  Future<void> _showLabelPrinterDialog(List<Product> products) async {
    await showDialog(
      context: context,
      builder: (context) => LabelPrinterDialog(products: products),
    );
  }

  // Totals calculations
  double get _subtotal => _cart.values.fold(0.0, (sum, i) => sum + i.grossSubtotal);
  double get _taxableSubtotal => _cart.values.fold(0.0, (sum, i) => sum + i.taxableAmount);
  double get _cgstTotal => _cart.values.fold(0.0, (sum, i) => sum + i.cgstAmount);
  double get _sgstTotal => _cart.values.fold(0.0, (sum, i) => sum + i.sgstAmount);
  double get _grandTotal => _cart.values.fold(0.0, (sum, i) => sum + i.lineTotal);

  @override
  Widget build(BuildContext context) {
    return BarcodeScannerListener(
      onBarcodeScanned: _handleBarcodeScan,
      child: Scaffold(
        appBar: AppBar(
          title: const Row(
            children: [
              Icon(Icons.point_of_sale_outlined),
              SizedBox(width: 8),
              Text('Smart Retail POS — Desktop Counter'),
            ],
          ),
          actions: [
            FutureBuilder<List<Product>>(
              future: _catalogFuture,
              builder: (context, snap) {
                if (!snap.hasData) return const SizedBox();
                return OutlinedButton.icon(
                  onPressed: () => _showLabelPrinterDialog(snap.data!),
                  icon: const Icon(Icons.qr_code_2),
                  label: const Text('Print Labels'),
                );
              },
            ),
            const SizedBox(width: 8),
            if (_heldBills.isNotEmpty)
              Padding(
                padding: const EdgeInsets.only(right: 8),
                child: Badge(
                  label: Text('${_heldBills.length}'),
                  child: OutlinedButton.icon(
                    onPressed: _showHeldBillsDialog,
                    icon: const Icon(Icons.pause_circle_outline),
                    label: const Text('Held Bills'),
                  ),
                ),
              ),
            Center(
              child: Padding(
                padding: const EdgeInsets.symmetric(horizontal: 16),
                child: Chip(
                  avatar: const Icon(Icons.shopping_cart, size: 18),
                  label: Text(
                    '${_cart.values.fold(0, (sum, i) => sum + i.quantity)} Items',
                    style: const TextStyle(fontWeight: FontWeight.bold),
                  ),
                ),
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

            final allProducts = snapshot.data!;
            final products = _searchQuery.isEmpty
                ? allProducts
                : allProducts
                    .where((p) =>
                        p.name.toLowerCase().contains(_searchQuery.toLowerCase()) ||
                        p.sku.toLowerCase().contains(_searchQuery.toLowerCase()) ||
                        p.barcode.contains(_searchQuery))
                    .toList();

            return LayoutBuilder(
              builder: (context, constraints) {
                return Row(
                  children: [
                    // Product Catalog & Search Column
                    Expanded(
                      flex: 3,
                      child: Column(
                        children: [
                          Padding(
                            padding: const EdgeInsets.fromLTRB(16, 12, 16, 4),
                            child: TextField(
                              controller: _searchController,
                              onChanged: (val) => setState(() => _searchQuery = val),
                              decoration: InputDecoration(
                                hintText: 'Scan barcode or search by product name / SKU...',
                                prefixIcon: const Icon(Icons.search),
                                suffixIcon: _searchQuery.isNotEmpty
                                    ? IconButton(
                                        icon: const Icon(Icons.clear),
                                        onPressed: () {
                                          _searchController.clear();
                                          setState(() => _searchQuery = '');
                                        },
                                      )
                                    : const Icon(Icons.qr_code_scanner, color: Colors.teal),
                                isDense: true,
                                border: OutlineInputBorder(
                                  borderRadius: BorderRadius.circular(10),
                                ),
                              ),
                            ),
                          ),
                          Expanded(
                            child: GridView.builder(
                              padding: const EdgeInsets.all(16),
                              gridDelegate: const SliverGridDelegateWithMaxCrossAxisExtent(
                                maxCrossAxisExtent: 240,
                                childAspectRatio: 1.3,
                                crossAxisSpacing: 12,
                                mainAxisSpacing: 12,
                              ),
                              itemCount: products.length,
                              itemBuilder: (context, index) {
                                final product = products[index];
                                final inCartQty = _cart[product.id]?.quantity ?? 0;

                                return Card(
                                  elevation: inCartQty > 0 ? 3 : 1,
                                  color: inCartQty > 0
                                      ? Theme.of(context).colorScheme.primaryContainer.withAlpha(80)
                                      : null,
                                  child: InkWell(
                                    borderRadius: BorderRadius.circular(12),
                                    onTap: () => _addProduct(product),
                                    child: Padding(
                                      padding: const EdgeInsets.all(12),
                                      child: Column(
                                        crossAxisAlignment: CrossAxisAlignment.start,
                                        children: [
                                          Row(
                                            mainAxisAlignment: MainAxisAlignment.spaceBetween,
                                            children: [
                                              Expanded(
                                                child: Text(
                                                  product.name,
                                                  style: Theme.of(context)
                                                      .textTheme
                                                      .titleMedium
                                                      ?.copyWith(fontWeight: FontWeight.bold),
                                                  maxLines: 1,
                                                  overflow: TextOverflow.ellipsis,
                                                ),
                                              ),
                                              if (inCartQty > 0)
                                                CircleAvatar(
                                                  radius: 12,
                                                  backgroundColor:
                                                      Theme.of(context).colorScheme.primary,
                                                  child: Text(
                                                    '$inCartQty',
                                                    style: const TextStyle(
                                                        color: Colors.white, fontSize: 12),
                                                  ),
                                                ),
                                            ],
                                          ),
                                          const SizedBox(height: 4),
                                          Text(
                                            'SKU: ${product.sku} | ${product.gstRate.toInt()}% GST',
                                            style: TextStyle(
                                                fontSize: 12, color: Colors.grey.shade700),
                                          ),
                                          const Spacer(),
                                          Row(
                                            mainAxisAlignment: MainAxisAlignment.spaceBetween,
                                            children: [
                                              Text(
                                                '₹${product.price.toStringAsFixed(2)}',
                                                style: const TextStyle(
                                                  fontSize: 16,
                                                  fontWeight: FontWeight.bold,
                                                  color: Colors.teal,
                                                ),
                                              ),
                                              const Icon(Icons.add_shopping_cart, size: 20),
                                            ],
                                          ),
                                        ],
                                      ),
                                    ),
                                  ),
                                );
                              },
                            ),
                          ),
                        ],
                      ),
                    ),

                    // Right Side: Active Cart & GST Summary Sidebar
                    SizedBox(
                      width: constraints.maxWidth < 900 ? 320 : 400,
                      child: Card(
                        margin: const EdgeInsets.all(16),
                        child: Padding(
                          padding: const EdgeInsets.all(16),
                          child: Column(
                            crossAxisAlignment: CrossAxisAlignment.start,
                            children: [
                              Row(
                                mainAxisAlignment: MainAxisAlignment.spaceBetween,
                                children: [
                                  Text(
                                    'Active Invoice Cart',
                                    style: Theme.of(context).textTheme.titleLarge?.copyWith(
                                          fontWeight: FontWeight.bold,
                                        ),
                                  ),
                                  if (_cart.isNotEmpty)
                                    IconButton(
                                      icon: const Icon(Icons.delete_sweep, color: Colors.red),
                                      onPressed: () => setState(_cart.clear),
                                      tooltip: 'Clear Cart',
                                    ),
                                ],
                              ),
                              const Divider(height: 16),

                              // Cart Line Items List
                              Expanded(
                                child: _cart.isEmpty
                                    ? const Center(
                                        child: Column(
                                          mainAxisSize: MainAxisSize.min,
                                          children: [
                                            Icon(Icons.shopping_cart_outlined,
                                                size: 48, color: Colors.grey),
                                            SizedBox(height: 8),
                                            Text(
                                              'Scan barcode or tap items to build invoice',
                                              style: TextStyle(color: Colors.grey),
                                              textAlign: TextAlign.center,
                                            ),
                                          ],
                                        ),
                                      )
                                    : ListView.separated(
                                        itemCount: _cart.values.length,
                                        separatorBuilder: (_, __) => const Divider(height: 1),
                                        itemBuilder: (context, index) {
                                          final item = _cart.values.elementAt(index);
                                          return ListTile(
                                            contentPadding: EdgeInsets.zero,
                                            title: Text(
                                              item.product.name,
                                              style: const TextStyle(fontWeight: FontWeight.w600),
                                            ),
                                            subtitle: Text(
                                              '${item.quantity} x ₹${item.product.price.toStringAsFixed(2)} | Taxable: ₹${item.taxableAmount.toStringAsFixed(2)}',
                                              style: const TextStyle(fontSize: 12),
                                            ),
                                            trailing: Row(
                                              mainAxisSize: MainAxisSize.min,
                                              children: [
                                                Text(
                                                  '₹${item.lineTotal.toStringAsFixed(2)}',
                                                  style:
                                                      const TextStyle(fontWeight: FontWeight.bold),
                                                ),
                                                IconButton(
                                                  icon: const Icon(Icons.remove_circle_outline,
                                                      size: 20),
                                                  onPressed: () => _removeProduct(item.product),
                                                ),
                                                IconButton(
                                                  icon: const Icon(Icons.add_circle_outline,
                                                      size: 20),
                                                  onPressed: () => _addProduct(item.product),
                                                ),
                                              ],
                                            ),
                                          );
                                        },
                                      ),
                              ),

                              const Divider(height: 20),

                              // GST Breakdown Summary Box
                              Container(
                                padding: const EdgeInsets.all(12),
                                decoration: BoxDecoration(
                                  color: Colors.grey.shade100,
                                  borderRadius: BorderRadius.circular(8),
                                ),
                                child: Column(
                                  children: [
                                    _buildSummaryRow('Subtotal (Gross):', _subtotal),
                                    _buildSummaryRow('Taxable Amount:', _taxableSubtotal),
                                    _buildSummaryRow('CGST Total:', _cgstTotal),
                                    _buildSummaryRow('SGST Total:', _sgstTotal),
                                    const Divider(height: 12),
                                    Row(
                                      mainAxisAlignment: MainAxisAlignment.spaceBetween,
                                      children: [
                                        const Text(
                                          'Grand Total:',
                                          style: TextStyle(
                                              fontWeight: FontWeight.bold, fontSize: 16),
                                        ),
                                        Text(
                                          '₹${_grandTotal.toStringAsFixed(2)}',
                                          style: const TextStyle(
                                            fontWeight: FontWeight.bold,
                                            fontSize: 20,
                                            color: Colors.teal,
                                          ),
                                        ),
                                      ],
                                    ),
                                  ],
                                ),
                              ),
                              const SizedBox(height: 12),

                              // Action Buttons: Hold & Checkout
                              Row(
                                children: [
                                  Expanded(
                                    child: OutlinedButton.icon(
                                      onPressed: _cart.isEmpty ? null : _holdCurrentBill,
                                      icon: const Icon(Icons.pause),
                                      label: const Text('Hold Bill'),
                                    ),
                                  ),
                                  const SizedBox(width: 8),
                                  Expanded(
                                    flex: 2,
                                    child: FilledButton.icon(
                                      onPressed: _cart.isEmpty ? null : _completeSale,
                                      icon: const Icon(Icons.payment),
                                      label: const Text('Checkout'),
                                    ),
                                  ),
                                ],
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
      ),
    );
  }

  Widget _buildSummaryRow(String label, double value) {
    return Padding(
      padding: const EdgeInsets.symmetric(vertical: 2),
      child: Row(
        mainAxisAlignment: MainAxisAlignment.spaceBetween,
        children: [
          Text(label, style: TextStyle(fontSize: 13, color: Colors.grey.shade700)),
          Text('₹${value.toStringAsFixed(2)}',
              style: const TextStyle(fontSize: 13, fontWeight: FontWeight.w500)),
        ],
      ),
    );
  }
}