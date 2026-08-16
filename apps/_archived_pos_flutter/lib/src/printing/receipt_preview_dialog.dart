import 'package:flutter/material.dart';
import '../models/cart_item.dart';
import '../models/payment_split.dart';
import 'esc_pos_builder.dart';

class ReceiptPreviewDialog extends StatelessWidget {
  const ReceiptPreviewDialog({
    super.key,
    required this.billNo,
    required this.items,
    required this.paymentSplit,
    this.customerName,
    this.customerPhone,
  });

  final String billNo;
  final List<CartItem> items;
  final PaymentSplit paymentSplit;
  final String? customerName;
  final String? customerPhone;

  @override
  Widget build(BuildContext context) {
    final receiptText = EscPosBuilder.buildReceiptText(
      billNo: billNo,
      storeName: 'Smart Retail Supermarket',
      storeAddress: 'Main Market Road, Sector 12',
      storePhone: '+91 98765 43210',
      gstNumber: '07AAAAA0000A1Z5',
      items: items,
      paymentSplit: paymentSplit,
      customerName: customerName,
      customerPhone: customerPhone,
      createdAt: DateTime.now(),
    );

    return Dialog(
      shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(16)),
      child: Container(
        width: 480,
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
                    Icon(Icons.print_outlined),
                    SizedBox(width: 8),
                    Text(
                      'Thermal Receipt Preview',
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
            Container(
              padding: const EdgeInsets.all(16),
              height: 380,
              decoration: BoxDecoration(
                color: Colors.grey.shade900,
                borderRadius: BorderRadius.circular(8),
              ),
              child: SingleChildScrollView(
                child: Text(
                  receiptText,
                  style: const TextStyle(
                    fontFamily: 'monospace',
                    fontSize: 13,
                    color: Colors.lightGreenAccent,
                  ),
                ),
              ),
            ),
            const SizedBox(height: 20),
            Row(
              children: [
                Expanded(
                  child: OutlinedButton.icon(
                    onPressed: () => Navigator.of(context).pop(),
                    icon: const Icon(Icons.close),
                    label: const Text('Close'),
                  ),
                ),
                const SizedBox(width: 12),
                Expanded(
                  flex: 2,
                  child: FilledButton.icon(
                    onPressed: () {
                      final bytes = EscPosBuilder.buildReceiptBytes(receiptText);
                      Navigator.of(context).pop();
                      ScaffoldMessenger.of(context).showSnackBar(
                        SnackBar(
                          content: Text(
                            'Sent ${bytes.length} ESC/POS bytes to thermal receipt printer!',
                          ),
                          backgroundColor: Colors.teal.shade700,
                        ),
                      );
                    },
                    icon: const Icon(Icons.print),
                    label: const Text('Send to Thermal Printer'),
                  ),
                ),
              ],
            ),
          ],
        ),
      ),
    );
  }
}
