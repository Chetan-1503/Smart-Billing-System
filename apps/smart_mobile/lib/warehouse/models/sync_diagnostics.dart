/// Outcome of one uploaded event.
class SyncEventResult {
  const SyncEventResult({required this.eventId, required this.status, this.error});

  final String eventId;

  /// processed | duplicate | failed
  final String status;
  final String? error;

  bool get isStored => status == 'processed' || status == 'duplicate';

  factory SyncEventResult.fromJson(Map<String, dynamic> json) {
    return SyncEventResult(
      eventId: json['event_id'] as String? ?? '',
      status: json['status'] as String? ?? 'failed',
      error: json['error'] as String?,
    );
  }
}

/// Parsed POST /sync/push response.
class SyncIngestResult {
  const SyncIngestResult({
    required this.accepted,
    required this.processed,
    required this.skippedDuplicates,
    required this.status,
    this.results = const [],
  });

  final List<SyncEventResult> results;
  final int accepted;
  final int processed;
  final int skippedDuplicates;
  final String status;

  factory SyncIngestResult.fromJson(Map<String, dynamic> json) {
    return SyncIngestResult(
      accepted: json['accepted'] as int? ?? 0,
      processed: json['processed'] as int? ?? 0,
      skippedDuplicates: json['skipped_duplicates'] as int? ?? 0,
      status: json['status'] as String? ?? '',
      results: [
        for (final result in json['results'] as List<dynamic>? ?? const [])
          SyncEventResult.fromJson(result as Map<String, dynamic>),
      ],
    );
  }
}

/// GET /sync/status — pending / processed / failed event counts.
class SyncStatus {
  const SyncStatus({
    required this.pending,
    required this.processed,
    required this.failed,
  });

  final int pending;
  final int processed;
  final int failed;

  factory SyncStatus.fromJson(Map<String, dynamic> json) {
    return SyncStatus(
      pending: json['pending'] as int? ?? 0,
      processed: json['processed'] as int? ?? 0,
      failed: json['failed'] as int? ?? 0,
    );
  }
}

/// GET /sync/events row — one server-side sync log entry.
class SyncLogEntry {
  const SyncLogEntry({
    required this.id,
    required this.eventType,
    required this.deviceId,
    required this.aggregateType,
    required this.aggregateId,
    required this.occurredAt,
    required this.status,
    required this.retryCount,
    this.errorDetail,
  });

  final String id;
  final String eventType;
  final String deviceId;
  final String aggregateType;

  /// The client event_id — the idempotency key.
  final String aggregateId;
  final String occurredAt;
  final String status;
  final String? errorDetail;
  final int retryCount;

  factory SyncLogEntry.fromJson(Map<String, dynamic> json) {
    return SyncLogEntry(
      id: json['id'] as String,
      eventType: json['event_type'] as String? ?? '',
      deviceId: json['device_id'] as String? ?? '',
      aggregateType: json['aggregate_type'] as String? ?? '',
      aggregateId: json['aggregate_id'] as String? ?? '',
      occurredAt: json['occurred_at'] as String? ?? '',
      status: json['status'] as String? ?? '',
      errorDetail: json['error_detail'] as String?,
      retryCount: json['retry_count'] as int? ?? 0,
    );
  }
}
