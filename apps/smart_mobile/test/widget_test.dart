import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:smart_mobile/warehouse/models/inventory_item.dart';
import 'package:smart_mobile/warehouse/models/sync_diagnostics.dart';
import 'package:smart_mobile/warehouse/models/sync_queue_item.dart';

InventoryItem item({bool weighted = false}) => InventoryItem(
  sku: 'RICE-001',
  name: 'Rice',
  barcode: '8901234567890',
  batchNo: 'BAT-1',
  expiryLabel: '2027-01-31',
  onHand: 3.25,
  reorderPoint: 5,
  isWeighted: weighted,
  quantityPrecision: 2,
);

void main() {
  test('an item is found by barcode, SKU or batch, in any case', () {
    for (final code in ['8901234567890', 'rice-001', ' BAT-1 ']) {
      expect(item().matches(code), isTrue, reason: code);
    }
    expect(item().matches('RICE'), isFalse);
  });

  test('only weighed goods keep decimals', () {
    expect(item(weighted: true).roundQuantity(2.3456), 2.35);
    expect(item().roundQuantity(2.3456), 2);
    expect(item(weighted: true).onHandLabel, '3.25');
  });

  test('a rejected event is not treated as uploaded', () {
    final result = SyncIngestResult.fromJson({
      'accepted': 3,
      'processed': 1,
      'skipped_duplicates': 1,
      'status': 'partial',
      'results': [
        {'event_id': 'a', 'status': 'processed'},
        {'event_id': 'b', 'status': 'duplicate'},
        {'event_id': 'c', 'status': 'failed', 'error': 'busy'},
      ],
    });
    expect([for (final r in result.results) r.isStored], [true, true, false]);
  });

  test('event times are sent in UTC, as the server requires', () {
    final event = SyncQueueItem(
      id: 1,
      eventId: 'a',
      deviceId: 'phone',
      eventType: 'STOCK_ADJUSTED',
      payload: jsonEncode({'adjustment_qty': -1}),
      occurredAt: DateTime(2026, 1, 15, 10),
      retryCount: 0,
    );
    expect(event.toJson()['occurred_at'], endsWith('Z'));
  });
}
