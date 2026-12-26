import 'dart:convert';

class SyncQueueItem {
  const SyncQueueItem({
    required this.id,
    required this.eventId,
    required this.deviceId,
    required this.eventType,
    required this.payload,
    required this.occurredAt,
    required this.retryCount,
  });

  final int id;
  final String eventId;
  final String deviceId;
  final String eventType;
  final String payload;
  final DateTime occurredAt;
  final int retryCount;

  Map<String, Object?> toJson() {
    return {
      'event_type': eventType,
      'event_id': eventId,
      'device_id': deviceId,
      'payload': jsonDecode(payload),
      'occurred_at': occurredAt.toUtc().toIso8601String(),
    };
  }
}
