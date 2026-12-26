using System.Text.Json;

namespace SMart.POS.LocalDatabase.Repositories;

public sealed class HeldBillRepository : IHeldBillRepository
{
    private readonly SqliteConnectionFactory _factory;

    public HeldBillRepository(SqliteConnectionFactory factory) => _factory = factory;

    public async Task<List<HeldBillRecord>> GetAllAsync(CancellationToken ct = default)
    {
        var results = new List<HeldBillRecord>();
        using var connection = _factory.CreateConnection();
        using var command = connection.CreateCommand();
        command.CommandText = "SELECT id, reference_name, cart_json, created_at FROM held_bills ORDER BY created_at DESC";
        using var reader = await command.ExecuteReaderAsync(ct);
        while (await reader.ReadAsync(ct))
        {
            if (JsonSerializer.Deserialize<HeldCart>(reader.GetString(2)) is { } cart)
            {
                results.Add(new HeldBillRecord(
                    Guid.Parse(reader.GetString(0)), reader.GetString(1), cart, DateTimeOffset.Parse(reader.GetString(3))));
            }
        }

        return results;
    }

    public async Task SaveAsync(HeldBillRecord bill, CancellationToken ct = default)
    {
        using var connection = _factory.CreateConnection();
        using var command = connection.CreateCommand();
        command.CommandText = "INSERT INTO held_bills (id, reference_name, cart_json, created_at) VALUES ($id, $name, $cart, $at)";
        command.Parameters.AddWithValue("$id", bill.Id.ToString());
        command.Parameters.AddWithValue("$name", bill.Label);
        command.Parameters.AddWithValue("$cart", JsonSerializer.Serialize(bill.Cart));
        command.Parameters.AddWithValue("$at", bill.CreatedAt.ToUniversalTime().ToString("O"));
        await command.ExecuteNonQueryAsync(ct);
    }

    public async Task DeleteAsync(Guid id, CancellationToken ct = default)
    {
        using var connection = _factory.CreateConnection();
        using var command = connection.CreateCommand();
        command.CommandText = "DELETE FROM held_bills WHERE id = $id";
        command.Parameters.AddWithValue("$id", id.ToString());
        await command.ExecuteNonQueryAsync(ct);
    }
}
