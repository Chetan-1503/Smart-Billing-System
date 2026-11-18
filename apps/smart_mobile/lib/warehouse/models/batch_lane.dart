import 'package:flutter/foundation.dart';

/// One batch/lot lane from GET /reports/batches.
@immutable
class BatchLane {
  const BatchLane({
    required this.batchId,
    required this.sku,
    required this.productName,
    required this.batchNo,
    required this.quantityOnHand,
    required this.batchStatus,
    this.productId,
    this.costPrice,
    this.mrp,
    this.expiryDate,
    this.daysToExpiry,
  });

  final String batchId;
  final String? productId;
  final String sku;
  final String productName;
  final String batchNo;
  final double quantityOnHand;
  final double? costPrice;
  final double? mrp;
  final String? expiryDate;
  final int? daysToExpiry;

  /// VALID | EXPIRING_SOON | EXPIRED | EMPTY
  final String batchStatus;

  bool get isExpiringSoon => batchStatus == 'EXPIRING_SOON';

  bool get isExpired => batchStatus == 'EXPIRED';

  bool get isEmpty => batchStatus == 'EMPTY';

  factory BatchLane.fromJson(Map<String, dynamic> json) {
    return BatchLane(
      batchId: json['batch_id'] as String,
      productId: json['product_id'] as String?,
      sku: json['sku'] as String? ?? '',
      productName: json['product_name'] as String? ?? '',
      batchNo: json['batch_no'] as String? ?? '',
      quantityOnHand: (json['quantity_on_hand'] as num?)?.toDouble() ?? 0,
      costPrice: (json['cost_price'] as num?)?.toDouble(),
      mrp: (json['mrp'] as num?)?.toDouble(),
      expiryDate: json['expiry_date'] as String?,
      daysToExpiry: (json['days_to_expiry'] as num?)?.toInt(),
      batchStatus: json['batch_status'] as String? ?? 'VALID',
    );
  }
}
