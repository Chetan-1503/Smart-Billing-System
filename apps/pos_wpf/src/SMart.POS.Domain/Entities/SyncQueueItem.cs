namespace SMart.POS.Domain.Entities;

public sealed class SyncQueueItem
{
    public long Id { get; set; }
    public string EventId { get; set; } = Guid.NewGuid().ToString("N");
    public string DeviceId { get; set; } = string.Empty;
    public string EventType { get; set; } = string.Empty;
    public string PayloadJson { get; set; } = "{}";
    public string Status { get; set; } = "PENDING";
    public DateTimeOffset OccurredAt { get; set; } = DateTimeOffset.Now;
    public DateTimeOffset CreatedAt { get; set; } = DateTimeOffset.Now;
    public DateTimeOffset? SyncedAt { get; set; }
    public string? LastError { get; set; }
    public int RetryCount { get; set; }

    public Dictionary<string, object> ToEnvelopeItem() => new()
    {
        ["event_id"] = EventId,
        ["device_id"] = DeviceId,
        ["event_type"] = EventType,
        ["payload"] = PayloadJson,
        ["occurred_at"] = OccurredAt.ToUniversalTime().ToString("O"),
    };
}