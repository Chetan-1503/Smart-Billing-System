class LoginResult {
  final String accessToken;
  final String refreshToken;
  final String tokenType;
  final String role;
  final String username;

  const LoginResult({
    required this.accessToken,
    required this.refreshToken,
    required this.tokenType,
    required this.role,
    required this.username,
  });

  factory LoginResult.fromJson(Map<String, dynamic> json) {
    return LoginResult(
      accessToken: json['access_token'] as String,
      refreshToken: json['refresh_token'] as String,
      tokenType: json['token_type'] as String? ?? 'Bearer',
      role: json['role'] as String? ?? '',
      username: json['username'] as String? ?? '',
    );
  }
}

class Product {
  final String id;
  final String sku;
  final String? barcode;
  final String name;
  final double mrp;
  final double costPrice;
  final double sellingPrice;
  final double gstRate;
  final int stockQuantity;
  final bool isActive;
  final bool isWeighted;
  final int quantityPrecision;

  const Product({
    required this.id,
    required this.sku,
    this.barcode,
    required this.name,
    required this.mrp,
    required this.costPrice,
    required this.sellingPrice,
    required this.gstRate,
    required this.stockQuantity,
    required this.isActive,
    this.isWeighted = false,
    this.quantityPrecision = 0,
  });

  factory Product.fromJson(Map<String, dynamic> json) {
    return Product(
      id: json['id'] as String,
      sku: json['sku'] as String,
      barcode: json['barcode'] as String?,
      name: json['name'] as String,
      mrp: (json['mrp'] as num).toDouble(),
      costPrice: (json['cost_price'] as num).toDouble(),
      sellingPrice: (json['selling_price'] as num).toDouble(),
      gstRate: (json['gst_rate'] as num).toDouble(),
      stockQuantity: json['stock_quantity'] as int? ?? 0,
      isActive: json['is_active'] as bool? ?? true,
      isWeighted: json['is_weighted'] as bool? ?? false,
      quantityPrecision: json['quantity_precision'] as int? ?? 0,
    );
  }
}

class InventoryRow {
  final String productId;
  final String sku;
  final String name;
  final int stockQuantity;
  final int minStockLevel;
  final String stockStatus;

  const InventoryRow({
    required this.productId,
    required this.sku,
    required this.name,
    required this.stockQuantity,
    required this.minStockLevel,
    required this.stockStatus,
  });

  factory InventoryRow.fromJson(Map<String, dynamic> json) {
    return InventoryRow(
      productId: json['product_id'] as String,
      sku: json['sku'] as String,
      name: json['name'] as String,
      stockQuantity: json['stock_quantity'] as int? ?? 0,
      minStockLevel: json['min_stock_level'] as int? ?? 0,
      stockStatus: json['stock_status'] as String? ?? 'IN_STOCK',
    );
  }
}

class InventoryAdjustResult {
  final String productId;
  final int adjustmentQty;
  final int quantityBefore;
  final int quantityAfter;

  const InventoryAdjustResult({
    required this.productId,
    required this.adjustmentQty,
    required this.quantityBefore,
    required this.quantityAfter,
  });

  factory InventoryAdjustResult.fromJson(Map<String, dynamic> json) {
    return InventoryAdjustResult(
      productId: json['product_id'] as String,
      adjustmentQty: json['adjustment_qty'] as int? ?? 0,
      quantityBefore: json['quantity_before'] as int? ?? 0,
      quantityAfter: json['quantity_after'] as int? ?? 0,
    );
  }
}

class Purchase {
  final String id;
  final String purchaseNo;
  final String supplierId;
  final String storeId;
  final String status;
  final double subtotal;
  final double taxAmount;
  final double discountAmount;
  final double grandTotal;
  final String createdAt;

  const Purchase({
    required this.id,
    required this.purchaseNo,
    required this.supplierId,
    required this.storeId,
    required this.status,
    required this.subtotal,
    required this.taxAmount,
    required this.discountAmount,
    required this.grandTotal,
    required this.createdAt,
  });

  factory Purchase.fromJson(Map<String, dynamic> json) {
    return Purchase(
      id: json['id'] as String,
      purchaseNo: json['purchase_no'] as String,
      supplierId: json['supplier_id'] as String,
      storeId: json['store_id'] as String,
      status: json['status'] as String? ?? 'ORDERED',
      subtotal: (json['subtotal'] as num).toDouble(),
      taxAmount: (json['tax_amount'] as num).toDouble(),
      discountAmount: (json['discount_amount'] as num).toDouble(),
      grandTotal: (json['grand_total'] as num).toDouble(),
      createdAt: json['created_at'] as String? ?? '',
    );
  }
}

class Supplier {
  final String id;
  final String code;
  final String name;
  final String? contactPerson;
  final String? phone;
  final String? email;
  final String? address;
  final String? gstin;
  final double outstandingAmount;

  const Supplier({
    required this.id,
    required this.code,
    required this.name,
    this.contactPerson,
    this.phone,
    this.email,
    this.address,
    this.gstin,
    required this.outstandingAmount,
  });

  factory Supplier.fromJson(Map<String, dynamic> json) {
    return Supplier(
      id: json['id'] as String,
      code: json['code'] as String,
      name: json['name'] as String,
      contactPerson: json['contact_person'] as String?,
      phone: json['phone'] as String?,
      email: json['email'] as String?,
      address: json['address'] as String?,
      gstin: json['gstin'] as String?,
      outstandingAmount: (json['outstanding_amount'] as num).toDouble(),
    );
  }
}

class SalesReportRow {
  final String saleDate;
  final int totalBills;
  final double totalRevenue;
  final double totalDiscounts;
  final double totalTax;
  final double avgBillValue;

  const SalesReportRow({
    required this.saleDate,
    required this.totalBills,
    required this.totalRevenue,
    required this.totalDiscounts,
    required this.totalTax,
    required this.avgBillValue,
  });

  factory SalesReportRow.fromJson(Map<String, dynamic> json) {
    return SalesReportRow(
      saleDate: json['sale_date'] as String,
      totalBills: json['total_bills'] as int? ?? 0,
      totalRevenue: (json['total_revenue'] as num).toDouble(),
      totalDiscounts: (json['total_discounts'] as num).toDouble(),
      totalTax: (json['total_tax'] as num).toDouble(),
      avgBillValue: (json['avg_bill_value'] as num).toDouble(),
    );
  }
}
