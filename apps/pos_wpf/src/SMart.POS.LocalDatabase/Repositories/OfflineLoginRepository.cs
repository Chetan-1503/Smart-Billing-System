namespace SMart.POS.LocalDatabase.Repositories;

public sealed class OfflineLoginRepository : IOfflineLoginRepository
{
    private readonly SqliteConnectionFactory _factory;

    public OfflineLoginRepository(SqliteConnectionFactory factory) => _factory = factory;

    public async Task SaveAsync(OfflineLogin login, CancellationToken ct = default)
    {
        using var connection = _factory.CreateConnection();
        using var command = connection.CreateCommand();
        command.CommandText = """
            INSERT INTO offline_logins (username, user_id, role, password_hash, verified_at)
            VALUES ($name, $id, $role, $hash, $at)
            ON CONFLICT(username) DO UPDATE SET
                user_id = excluded.user_id,
                role = excluded.role,
                password_hash = excluded.password_hash,
                verified_at = excluded.verified_at
            """;
        command.Parameters.AddWithValue("$name", login.Username);
        command.Parameters.AddWithValue("$id", login.UserId.ToString());
        command.Parameters.AddWithValue("$role", login.Role);
        command.Parameters.AddWithValue("$hash", login.PasswordHash);
        command.Parameters.AddWithValue("$at", login.VerifiedAt.ToUniversalTime().ToString("O"));
        await command.ExecuteNonQueryAsync(ct);
    }

    public async Task<OfflineLogin?> GetAsync(string username, CancellationToken ct = default)
    {
        using var connection = _factory.CreateConnection();
        using var command = connection.CreateCommand();
        command.CommandText = "SELECT username, user_id, role, password_hash, verified_at FROM offline_logins WHERE username = $name";
        command.Parameters.AddWithValue("$name", username);
        using var reader = await command.ExecuteReaderAsync(ct);
        return await reader.ReadAsync(ct)
            ? new OfflineLogin(reader.GetString(0), Guid.Parse(reader.GetString(1)), reader.GetString(2),
                reader.GetString(3), DateTimeOffset.Parse(reader.GetString(4)))
            : null;
    }

    public async Task DeleteAsync(string username, CancellationToken ct = default)
    {
        using var connection = _factory.CreateConnection();
        using var command = connection.CreateCommand();
        command.CommandText = "DELETE FROM offline_logins WHERE username = $name";
        command.Parameters.AddWithValue("$name", username);
        await command.ExecuteNonQueryAsync(ct);
    }
}
