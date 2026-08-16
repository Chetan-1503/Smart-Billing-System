import '../models/product.dart';

class ZplBuilder {
  /// Generates ZPL II Zebra Printer commands for 50mm x 25mm barcode stickers
  static String buildSingleLabel({
    required Product product,
    required String storeName,
    int labelWidthDots = 400,
    int labelHeightDots = 200,
  }) {
    final barcode = product.barcode;
    final mrp = product.price.toStringAsFixed(2);
    final offerPrice = (product.price * 0.95).toStringAsFixed(2); // 5% discount tag demo

    return '''
^XA
^PW$labelWidthDots
^LL$labelHeightDots
^CF0,24
^FO20,15^FD$storeName^FS
^CF0,20
^FO20,42^FD${product.name}^FS
^BY2,2,40
^FO20,70^BCN,40,Y,N,N^FD$barcode^FS
^CF0,18
^FO20,135^FDMRP: RS $mrp^FS
^CF0,22
^FO220,135^FDPAY: RS $offerPrice^FS
^CF0,14
^FO20,165^FDSKU: ${product.sku} | GST: ${product.gstRate.toInt()}%^FS
^XZ
''';
  }

  /// Generates batch ZPL code for multiple product labels
  static String buildBatchLabels({
    required List<MapEntry<Product, int>> items,
    required String storeName,
  }) {
    final buffer = StringBuffer();
    for (final entry in items) {
      final product = entry.key;
      final quantity = entry.value;
      for (int i = 0; i < quantity; i++) {
        buffer.write(buildSingleLabel(product: product, storeName: storeName));
      }
    }
    return buffer.toString();
  }
}
