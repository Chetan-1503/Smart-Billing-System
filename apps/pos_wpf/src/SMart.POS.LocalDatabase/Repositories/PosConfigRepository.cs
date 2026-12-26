using Microsoft.Data.Sqlite;
using SMart.POS.Domain.Entities;

namespace SMart.POS.LocalDatabase.Repositories;

public sealed class PosConfigRepository : IPosConfigRepository
{
    private readonly SqliteConnectionFactory _factory;

    public PosConfigRepository(SqliteConnectionFactory factory) => _factory = factory;

    public async Task<PosConfig> LoadAsync(CancellationToken ct = default)
    {
        var config = new PosConfig
        {
            // Lets a second counter get its own bill series on first start.
            TerminalCode = Environment.GetEnvironmentVariable("SMART_TERMINAL_CODE") is { Length: > 0 } code ? code : "POS-01",
        };
        using var connection = _factory.CreateConnection();
        using var command = connection.CreateCommand();
        command.CommandText = "SELECT key, value FROM pos_config";
        using var reader = await command.ExecuteReaderAsync(ct);
        while (await reader.ReadAsync(ct))
        {
            Apply(config, reader.GetString(0), reader.GetString(1));
        }

        return config;
    }

    public async Task SaveAsync(PosConfig config, CancellationToken ct = default)
    {
        using var connection = _factory.CreateConnection();
        using var transaction = connection.BeginTransaction();
        await WriteAsync(connection, transaction, config, ct);
        transaction.Commit();
    }

    internal static async Task WriteAsync(
        SqliteConnection connection, SqliteTransaction transaction, PosConfig config, CancellationToken ct)
    {
        var entries = new Dictionary<string, string>
        {
            ["TerminalId"] = config.TerminalId.ToString(),
            ["TerminalCode"] = config.TerminalCode,
            ["StoreName"] = config.StoreName,
            ["StoreAddress"] = config.StoreAddress,
            ["StorePhone"] = config.StorePhone,
            ["Gstin"] = config.Gstin,
            ["ApiBaseUrl"] = config.ApiBaseUrl,
            ["ReceiptPrinterName"] = config.ReceiptPrinterName,
            ["LabelPrinterName"] = config.LabelPrinterName,
            ["CashDrawerEnabled"] = config.CashDrawerEnabled.ToString(),
            ["NextBillNumber"] = config.NextBillNumber.ToString(),
            ["BillSeries"] = config.BillSeries,
        };

        foreach (var (key, value) in entries)
        {
            using var command = connection.CreateCommand();
            command.Transaction = transaction;
            command.CommandText = """
                INSERT INTO pos_config (key, value) VALUES ($key, $value)
                ON CONFLICT(key) DO UPDATE SET value = excluded.value
                """;
            command.Parameters.AddWithValue("$key", key);
            command.Parameters.AddWithValue("$value", value);
            await command.ExecuteNonQueryAsync(ct);
        }
    }

    private static void Apply(PosConfig config, string key, string value)
    {
        switch (key)
        {
            case nameof(PosConfig.TerminalId) when Guid.TryParse(value, out var g):
                config.TerminalId = g;
                break;
            case nameof(PosConfig.TerminalCode):
                config.TerminalCode = value;
                break;
            case nameof(PosConfig.StoreName):
                config.StoreName = value;
                break;
            case nameof(PosConfig.StoreAddress):
                config.StoreAddress = value;
                break;
            case nameof(PosConfig.StorePhone):
                config.StorePhone = value;
                break;
            case nameof(PosConfig.Gstin):
                config.Gstin = value;
                break;
            case nameof(PosConfig.ApiBaseUrl):
                config.ApiBaseUrl = value;
                break;
            case nameof(PosConfig.ReceiptPrinterName):
                config.ReceiptPrinterName = value;
                break;
            case nameof(PosConfig.LabelPrinterName):
                config.LabelPrinterName = value;
                break;
            case nameof(PosConfig.CashDrawerEnabled) when bool.TryParse(value, out var b):
                config.CashDrawerEnabled = b;
                break;
            case nameof(PosConfig.NextBillNumber) when int.TryParse(value, out var n):
                config.NextBillNumber = n;
                break;
            case nameof(PosConfig.BillSeries):
                config.BillSeries = value;
                break;
        }
    }
}
