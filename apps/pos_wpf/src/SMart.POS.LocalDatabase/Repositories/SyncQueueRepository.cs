using Microsoft.Data.Sqlite;
using SMart.POS.Domain.Entities;

namespace SMart.POS.LocalDatabase.Repositories;

public sealed class SyncQueueRepository : ISyncQueueRepository
{
    private readonly SqliteConnectionFactory _factory;

    public SyncQueueRepository(SqliteConnectionFactory factory) => _factory = factory;

    public async Task EnqueueAsync(SyncQueueItem item, CancellationToken ct = default)
    {
        using var connection = _factory.CreateConnection();
        using var transaction = connection.BeginTransaction();
        await WriteAsync(connection, transaction, item, ct);
        transaction.Commit();
    }

    internal static async Task WriteAsync(
        SqliteConnection connection, SqliteTransaction transaction, SyncQueueItem item, CancellationToken ct)
    {
        using var command = connection.CreateCommand();
        command.Transaction = transaction;
        command.CommandText = """
            INSERT INTO sync_queue (event_id, device_id, event_type, payload, status, occurred_at, created_at)
            VALUES ($event, $device, $type, $payload, 'PENDING', $occurred, $created)
            ON CONFLICT(event_id) DO NOTHING
            """;
        command.Parameters.AddWithValue("$event", item.EventId);
        command.Parameters.AddWithValue("$device", item.DeviceId);
        command.Parameters.AddWithValue("$type", item.EventType);
        command.Parameters.AddWithValue("$payload", item.PayloadJson);
        command.Parameters.AddWithValue("$occurred", item.OccurredAt.ToUniversalTime().ToString("O"));
        command.Parameters.AddWithValue("$created", item.CreatedAt.ToUniversalTime().ToString("O"));
        await command.ExecuteNonQueryAsync(ct);
    }

    public async Task<List<SyncQueueItem>> GetPendingAsync(int limit = 100, CancellationToken ct = default)
    {
        var results = new List<SyncQueueItem>();
        using var connection = _factory.CreateConnection();
        using var command = connection.CreateCommand();
        command.CommandText = """
            SELECT id, event_id, device_id, event_type, payload, status, occurred_at, created_at, synced_at, last_error, retry_count
            FROM sync_queue
            WHERE status = 'PENDING'
            -- Failing events go last, so one bad bill never blocks the rest.
            ORDER BY retry_count ASC, created_at ASC
            LIMIT $limit
            """;
        command.Parameters.AddWithValue("$limit", limit);

        using var reader = await command.ExecuteReaderAsync(ct);
        while (await reader.ReadAsync(ct))
        {
            results.Add(Read(reader));
        }

        return results;
    }

    public async Task MarkSyncedAsync(long id, CancellationToken ct = default)
    {
        using var connection = _factory.CreateConnection();
        using var command = connection.CreateCommand();
        command.CommandText = "UPDATE sync_queue SET status = 'SYNCED', synced_at = $now, last_error = NULL WHERE id = $id";
        command.Parameters.AddWithValue("$now", DateTimeOffset.UtcNow.ToString("O"));
        command.Parameters.AddWithValue("$id", id);
        await command.ExecuteNonQueryAsync(ct);
    }

    /// <summary>Remember why an event failed. It stays PENDING and is sent again.</summary>
    public async Task MarkFailedAsync(long id, string error, CancellationToken ct = default)
    {
        using var connection = _factory.CreateConnection();
        using var command = connection.CreateCommand();
        command.CommandText = """
            UPDATE sync_queue
            SET last_error = $error, retry_count = retry_count + 1
            WHERE id = $id
            """;
        command.Parameters.AddWithValue("$error", error);
        command.Parameters.AddWithValue("$id", id);
        await command.ExecuteNonQueryAsync(ct);
    }

    public async Task<int> PendingCountAsync(CancellationToken ct = default)
    {
        using var connection = _factory.CreateConnection();
        using var command = connection.CreateCommand();
        command.CommandText = "SELECT COUNT(*) FROM sync_queue WHERE status = 'PENDING'";
        var result = await command.ExecuteScalarAsync(ct);
        return Convert.ToInt32(result);
    }

    private static SyncQueueItem Read(SqliteDataReader reader) => new()
    {
        Id = reader.GetInt64(0),
        EventId = reader.GetString(1),
        DeviceId = reader.GetString(2),
        EventType = reader.GetString(3),
        PayloadJson = reader.GetString(4),
        Status = reader.GetString(5),
        OccurredAt = DateTimeOffset.Parse(reader.GetString(6)),
        CreatedAt = DateTimeOffset.Parse(reader.GetString(7)),
        SyncedAt = reader.IsDBNull(8) ? null : DateTimeOffset.Parse(reader.GetString(8)),
        LastError = reader.IsDBNull(9) ? null : reader.GetString(9),
        RetryCount = reader.GetInt32(10),
    };
}
