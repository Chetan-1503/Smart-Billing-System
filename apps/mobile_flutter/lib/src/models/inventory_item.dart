class InventoryItem {
  const InventoryItem({
    required this.sku,
    required this.name,
    required this.batchNo,
    required this.expiryLabel,
    required this.onHand,
    required this.reorderPoint,
  });

  final String sku;
  final String name;
  final String batchNo;
  final String expiryLabel;
  final int onHand;
  final int reorderPoint;

  InventoryItem copyWith({int? onHand}) {
    return InventoryItem(
      sku: sku,
      name: name,
      batchNo: batchNo,
      expiryLabel: expiryLabel,
      onHand: onHand ?? this.onHand,
      reorderPoint: reorderPoint,
    );
  }
}