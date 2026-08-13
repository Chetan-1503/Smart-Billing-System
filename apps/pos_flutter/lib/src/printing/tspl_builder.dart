import '../models/product.dart';

class TsplBuilder {
  /// Generates TSPL TSC Printer commands for 50mm x 25mm barcode stickers
  static String buildSingleLabel({
    required Product product,
    required String storeName,
  }) {
    final barcode = product.barcode;
    final mrp = product.price.toStringAsFixed(2);

    return '''
SIZE 50 mm, 25 mm
GAP 3 mm, 0 mm
DIRECTION 1
CLS
TEXT 20,10,"3",0,1,1,"$storeName"
TEXT 20,35,"2",0,1,1,"${product.name}"
BARCODE 20,65,"128",40,1,0,2,2,"$barcode"
TEXT 20,120,"2",0,1,1,"MRP: Rs $mrp | GST: ${product.gstRate.toInt()}%"
PRINT 1,1
''';
  }

  static String buildBatchLabels({
    required List<MapEntry<Product, int>> items,
    required String storeName,
  }) {
    final buffer = StringBuffer();
    for (final entry in items) {
      final product = entry.key;
      final quantity = entry.value;
      final tspl = buildSingleLabel(product: product, storeName: storeName);
      // Replace PRINT 1,1 with PRINT <quantity>,1
      final customPrint = tspl.replaceAll('PRINT 1,1', 'PRINT $quantity,1');
      buffer.write(customPrint);
    }
    return buffer.toString();
  }
}
