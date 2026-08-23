using SMart.POS.Networking;

namespace SMart.POS.Infrastructure;

public sealed class AuthService
{
    private readonly ApiClient _api;

    public AuthService(ApiClient api) => _api = api;

    public string? Username { get; private set; }
    public string? Role { get; private set; }
    public bool IsAuthenticated => _api.AccessToken is not null;

    public async Task<bool> LoginAsync(string username, string password, CancellationToken ct = default)
    {
        var result = await _api.LoginAsync(username, password, ct);
        if (result is null)
        {
            return false;
        }

        Username = result.Username;
        Role = result.Role;
        return true;
    }

    public void Logout()
    {
        _api.AccessToken = null;
        _api.RefreshToken = null;
        Username = null;
        Role = null;
    }
}