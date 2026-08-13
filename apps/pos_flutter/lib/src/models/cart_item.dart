import 'product.dart';

class CartItem {
  const CartItem({
    required this.product,
    required this.quantity,
    this.discountAmount = 0.0,
  });

  final Product product;
  final int quantity;
  final double discountAmount;

  double get grossSubtotal => product.price * quantity;
  double get totalDiscount => discountAmount;
  double get netSubtotal => (grossSubtotal - totalDiscount).clamp(0.0, double.infinity);

  /// Taxable amount calculated as price before GST (inclusive GST model)
  double get taxableAmount => netSubtotal / (1 + (product.gstRate / 100));
  double get totalGst => netSubtotal - taxableAmount;
  double get cgstAmount => totalGst / 2;
  double get sgstAmount => totalGst / 2;
  double get lineTotal => netSubtotal;

  CartItem copyWith({
    Product? product,
    int? quantity,
    double? discountAmount,
  }) {
    return CartItem(
      product: product ?? this.product,
      quantity: quantity ?? this.quantity,
      discountAmount: discountAmount ?? this.discountAmount,
    );
  }
}