class Product {
  const Product({
    required this.id,
    required this.sku,
    required this.barcode,
    required this.name,
    required this.price,
    this.gstRate = 18.0,
  });

  final int id;
  final String sku;
  final String barcode;
  final String name;
  final double price;
  final double gstRate;
}