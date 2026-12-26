using SMart.POS.Application;
using SMart.POS.LocalDatabase.Repositories;
using SMart.POS.Networking;

namespace SMart.POS.Infrastructure;

/// <summary>
/// Signs users in. The server decides whenever it can be reached. Without it,
/// anyone who signed in at this counter during the last week can still open
/// the till, so a network or power failure does not close the shop.
/// </summary>
public sealed class AuthService : ICurrentUser
{
    private static readonly TimeSpan OfflineLimit = TimeSpan.FromDays(7);

    private readonly ApiClient _api;
    private readonly IOfflineLoginRepository _offline;

    /// <summary>Held in memory only, until the server confirms an offline login.</summary>
    private string? _unconfirmedPassword;

    public AuthService(ApiClient api, IOfflineLoginRepository offline)
    {
        _api = api;
        _offline = offline;
    }

    public Guid UserId { get; private set; }
    public string? Username { get; private set; }
    public string? Role { get; private set; }
    public bool IsAuthenticated => Username is not null;
    public bool IsOffline => IsAuthenticated && _api.AccessToken is null;

    public async Task<bool> LoginAsync(string username, string password, CancellationToken ct = default)
    {
        LoginResult? result;
        try
        {
            result = await _api.LoginAsync(username, password, ct);
        }
        catch (Exception ex) when (ex is HttpRequestException or TaskCanceledException && !ct.IsCancellationRequested)
        {
            return await LoginOfflineAsync(username, password, ct);
        }

        if (result is null)
        {
            // The server said no: a changed password must stop working offline too.
            await ForgetIfMatchesAsync(username, password, ct);
            return false;
        }

        await AcceptAsync(result, password, ct);
        return true;
    }

    /// <summary>Turn an offline login into a real session once the server answers.</summary>
    public async Task<bool> ReconnectAsync(CancellationToken ct = default)
    {
        if (Username is null || _unconfirmedPassword is null)
        {
            return false;
        }

        var password = _unconfirmedPassword;
        var result = await _api.LoginAsync(Username, password, ct);
        if (result is null)
        {
            _unconfirmedPassword = null;
            await _offline.DeleteAsync(Username, ct);
            return false;
        }

        await AcceptAsync(result, password, ct);
        return true;
    }

    public void Logout()
    {
        _ = _api.LogoutAsync();
        _unconfirmedPassword = null;
        UserId = Guid.Empty;
        Username = null;
        Role = null;
    }

    private async Task AcceptAsync(LoginResult result, string password, CancellationToken ct)
    {
        UserId = result.UserId;
        Username = result.Username;
        Role = result.Role;
        _unconfirmedPassword = null;
        await _offline.SaveAsync(
            new OfflineLogin(result.Username, result.UserId, result.Role, PasswordHash.Create(password), DateTimeOffset.UtcNow), ct);
    }

    private async Task<bool> LoginOfflineAsync(string username, string password, CancellationToken ct)
    {
        var known = await _offline.GetAsync(username, ct);
        if (known is null || DateTimeOffset.UtcNow - known.VerifiedAt > OfflineLimit || !PasswordHash.Verify(password, known.PasswordHash))
        {
            return false;
        }

        UserId = known.UserId;
        Username = known.Username;
        Role = known.Role;
        _unconfirmedPassword = password;
        return true;
    }

    private async Task ForgetIfMatchesAsync(string username, string password, CancellationToken ct)
    {
        if (await _offline.GetAsync(username, ct) is { } known && PasswordHash.Verify(password, known.PasswordHash))
        {
            await _offline.DeleteAsync(username, ct);
        }
    }
}
