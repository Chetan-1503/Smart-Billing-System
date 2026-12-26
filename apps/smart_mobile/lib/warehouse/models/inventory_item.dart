import 'dart:math' as math;

const String defaultShelfLocation = 'Aisle 1 - Shelf A';

class InventoryItem {
  const InventoryItem({
    required this.sku,
    required this.name,
    required this.batchNo,
    required this.expiryLabel,
    required this.onHand,
    required this.reorderPoint,
    this.productId,
    this.barcode,
    this.isWeighted = false,
    this.quantityPrecision = 0,
    this.shelfLocation = defaultShelfLocation,
    this.category = 'General Grocery',
    this.mrp = 100.0,
    this.gstRate = 18.0,
  });

  final String sku;
  final String name;
  final String batchNo;
  final String expiryLabel;
  final double onHand;
  final int reorderPoint;
  final String? productId;
  final String? barcode;
  final bool isWeighted;
  final int quantityPrecision;
  final String shelfLocation;
  final String category;
  final double mrp;
  final double gstRate;

  bool get isLowStock => onHand <= reorderPoint;

  /// 12 for pieces, 3.25 for weighed goods.
  String get onHandLabel =>
      isWeighted ? onHand.toStringAsFixed(quantityPrecision.clamp(0, 6)) : onHand.toStringAsFixed(0);

  /// True when [code] is this item's barcode, SKU or batch number.
  bool matches(String code) {
    final wanted = code.trim().toLowerCase();
    return [sku, barcode, batchNo].any((value) => value != null && value.toLowerCase() == wanted);
  }

  /// Rounds a physical count to the item's configured precision (whole units
  /// for unweighted SKUs, up to 6 decimals for weighted scale items).
  double roundQuantity(double value) {
    if (!isWeighted) {
      return value.roundToDouble();
    }
    final precision = quantityPrecision.clamp(0, 6);
    if (precision == 0) {
      return value.roundToDouble();
    }
    final factor = math.pow(10.0, precision).toDouble();
    return (value * factor).round() / factor;
  }

  InventoryItem copyWith({double? onHand, String? shelfLocation}) {
    return InventoryItem(
      sku: sku,
      name: name,
      batchNo: batchNo,
      expiryLabel: expiryLabel,
      onHand: onHand ?? this.onHand,
      reorderPoint: reorderPoint,
      productId: productId,
      barcode: barcode,
      isWeighted: isWeighted,
      quantityPrecision: quantityPrecision,
      shelfLocation: shelfLocation ?? this.shelfLocation,
      category: category,
      mrp: mrp,
      gstRate: gstRate,
    );
  }
}
