class InventoryItem {
  const InventoryItem({
    required this.sku,
    required this.name,
    required this.batchNo,
    required this.expiryLabel,
    required this.onHand,
    required this.reorderPoint,
    this.shelfLocation = 'Aisle 1 - Shelf A',
    this.category = 'General Grocery',
    this.mrp = 100.0,
    this.gstRate = 18.0,
  });

  final String sku;
  final String name;
  final String batchNo;
  final String expiryLabel;
  final int onHand;
  final int reorderPoint;
  final String shelfLocation;
  final String category;
  final double mrp;
  final double gstRate;

  InventoryItem copyWith({
    int? onHand,
    String? shelfLocation,
  }) {
    return InventoryItem(
      sku: sku,
      name: name,
      batchNo: batchNo,
      expiryLabel: expiryLabel,
      onHand: onHand ?? this.onHand,
      reorderPoint: reorderPoint,
      shelfLocation: shelfLocation ?? this.shelfLocation,
      category: category,
      mrp: mrp,
      gstRate: gstRate,
    );
  }
}