import 'dart:convert';
import 'cart_item.dart';

class HeldBill {
  const HeldBill({
    required this.id,
    required this.referenceName,
    required this.items,
    required this.createdAt,
  });

  final int id;
  final String referenceName;
  final List<CartItem> items;
  final DateTime createdAt;

  double get grandTotal => items.fold(0.0, (sum, item) => sum + item.lineTotal);

  Map<String, dynamic> toMap() {
    return {
      'id': id,
      'reference_name': referenceName,
      'cart_json': jsonEncode(
        items
            .map(
              (item) => {
                'product_id': item.product.id,
                'sku': item.product.sku,
                'barcode': item.product.barcode,
                'name': item.product.name,
                'price': item.product.price,
                'gst_rate': item.product.gstRate,
                'quantity': item.quantity,
                'discount_amount': item.discountAmount,
              },
            )
            .toList(),
      ),
      'created_at': createdAt.toIso8601String(),
    };
  }
}
