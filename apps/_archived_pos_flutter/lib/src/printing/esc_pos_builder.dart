import 'dart:convert';
import '../models/cart_item.dart';
import '../models/payment_split.dart';

class EscPosBuilder {
  /// Generates human-readable thermal receipt text (80mm / 48 column width format)
  static String buildReceiptText({
    required String billNo,
    required String storeName,
    required String storeAddress,
    required String storePhone,
    required String gstNumber,
    required List<CartItem> items,
    required PaymentSplit paymentSplit,
    String? customerName,
    String? customerPhone,
    required DateTime createdAt,
  }) {
    final buffer = StringBuffer();
    final width = 44;

    String center(String text) {
      if (text.length >= width) return text.substring(0, width);
      final leftPad = (width - text.length) ~/ 2;
      return ' ' * leftPad + text;
    }

    String line() => '-' * width;
    String row(String left, String right) {
      final available = width - right.length;
      if (left.length > available) {
        return left.substring(0, available - 1) + ' ' + right;
      }
      return left + ' ' * (width - left.length - right.length) + right;
    }

    buffer.writeln(center(storeName.toUpperCase()));
    buffer.writeln(center(storeAddress));
    buffer.writeln(center('Phone: $storePhone | GSTIN: $gstNumber'));
    buffer.writeln(line());
    buffer.writeln(row('Invoice No: $billNo', createdAt.toString().substring(0, 16)));
    if (customerName != null || customerPhone != null) {
      buffer.writeln(row('Customer: ${customerName ?? "Guest"}', customerPhone ?? ''));
    }
    buffer.writeln(line());
    buffer.writeln(row('ITEM DESCRIPTION', 'QTY x PRICE   TOTAL'));
    buffer.writeln(line());

    double grossSubtotal = 0.0;
    double taxableTotal = 0.0;
    double cgstTotal = 0.0;
    double sgstTotal = 0.0;
    double grandTotal = 0.0;

    for (final item in items) {
      grossSubtotal += item.grossSubtotal;
      taxableTotal += item.taxableAmount;
      cgstTotal += item.cgstAmount;
      sgstTotal += item.sgstAmount;
      grandTotal += item.lineTotal;

      final nameLine = item.product.name.length > 22
          ? item.product.name.substring(0, 22)
          : item.product.name;
      final priceLine = '${item.quantity} x ${item.product.price.toStringAsFixed(2)}';
      final totalLine = '₹${item.lineTotal.toStringAsFixed(2)}';

      buffer.writeln(row(nameLine, '$priceLine $totalLine'));
    }

    buffer.writeln(line());
    buffer.writeln(row('Gross Subtotal:', '₹${grossSubtotal.toStringAsFixed(2)}'));
    buffer.writeln(row('Taxable Amount:', '₹${taxableTotal.toStringAsFixed(2)}'));
    buffer.writeln(row('CGST (Central Tax):', '₹${cgstTotal.toStringAsFixed(2)}'));
    buffer.writeln(row('SGST (State Tax):', '₹${sgstTotal.toStringAsFixed(2)}'));
    buffer.writeln(line());
    buffer.writeln(row('NET GRAND TOTAL:', '₹${grandTotal.toStringAsFixed(2)}'));
    buffer.writeln(line());

    buffer.writeln('PAYMENT TENDER BREAKDOWN:');
    if (paymentSplit.cash > 0) buffer.writeln(row('  Cash:', '₹${paymentSplit.cash.toStringAsFixed(2)}'));
    if (paymentSplit.card > 0) buffer.writeln(row('  Card/POS:', '₹${paymentSplit.card.toStringAsFixed(2)}'));
    if (paymentSplit.upi > 0) buffer.writeln(row('  UPI/QR:', '₹${paymentSplit.upi.toStringAsFixed(2)}'));
    if (paymentSplit.credit > 0) buffer.writeln(row('  Store Credit:', '₹${paymentSplit.credit.toStringAsFixed(2)}'));
    buffer.writeln(line());
    buffer.writeln(center('Thank you for shopping with us!'));
    buffer.writeln(center('Goods once sold can be returned within 7 days.'));
    buffer.writeln('\n\n\n'); // Feed lines for cutter

    return buffer.toString();
  }

  /// Generates ESC/POS raw binary bytes with initialization, bold text, cut, and cash drawer commands
  static List<int> buildReceiptBytes(String formattedText) {
    final List<int> bytes = [];

    // ESC @ -> Initialize printer
    bytes.addAll([0x1B, 0x40]);
    // Character code table (PC437)
    bytes.addAll([0x1B, 0x74, 0x00]);

    bytes.addAll(utf8.encode(formattedText));

    // ESC p 0 25 250 -> Open cash drawer
    bytes.addAll([0x1B, 0x70, 0x00, 0x19, 0xFA]);

    // GS V 66 0 -> Full paper cut
    bytes.addAll([0x1D, 0x56, 0x42, 0x00]);

    return bytes;
  }
}
