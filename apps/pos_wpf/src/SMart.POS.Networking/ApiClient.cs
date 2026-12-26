using System.Net;
using System.Net.Http.Headers;
using System.Net.Http.Json;
using System.Text.Json;
using System.Text.Json.Serialization;

namespace SMart.POS.Networking;

public sealed class ApiClient
{
    private readonly HttpClient _http;
    private readonly JsonSerializerOptions _jsonOptions;

    public ApiClient(string baseUrl, HttpMessageHandler? handler = null)
    {
        _http = new HttpClient(handler ?? new HttpClientHandler())
        {
            BaseAddress = new Uri(baseUrl),
            Timeout = TimeSpan.FromSeconds(10),
        };
        _jsonOptions = new JsonSerializerOptions
        {
            PropertyNamingPolicy = JsonNamingPolicy.CamelCase,
            DefaultIgnoreCondition = JsonIgnoreCondition.WhenWritingNull,
        };
    }

    public string? AccessToken { get; set; }

    public string? RefreshToken { get; set; }

    public async Task<LoginResult?> LoginAsync(string username, string password, CancellationToken ct = default)
    {
        var response = await _http.PostAsJsonAsync("/auth/login", new
        {
            username,
            password,
        }, _jsonOptions, ct);

        if (response.StatusCode == HttpStatusCode.Unauthorized)
        {
            return null; // wrong password — not the same thing as being offline
        }

        response.EnsureSuccessStatusCode();
        var result = await response.Content.ReadFromJsonAsync<LoginResult>(_jsonOptions, ct);
        if (result is not null)
        {
            AccessToken = result.AccessToken;
            RefreshToken = result.RefreshToken;
        }

        return result;
    }

    public async Task<SyncPushResult?> PushSyncEventsAsync(
        IEnumerable<Dictionary<string, object>> events,
        CancellationToken ct = default)
    {
        using var response = await SendAsync(HttpMethod.Post, "/sync/push", new { events }, ct);
        if (!response.IsSuccessStatusCode)
        {
            var body = await response.Content.ReadAsStringAsync(ct);
            throw new HttpRequestException($"Sync push failed: HTTP {(int)response.StatusCode} {body}");
        }

        return await response.Content.ReadFromJsonAsync<SyncPushResult>(_jsonOptions, ct);
    }

    public Task<List<ProductDto>?> FetchProductsAsync(CancellationToken ct = default) =>
        GetListAsync<ProductDto>("/products", ct);

    public Task<List<ProductBarcodeDto>?> FetchBarcodesAsync(CancellationToken ct = default) =>
        GetListAsync<ProductBarcodeDto>("/products/barcodes", ct);

    private async Task<List<T>?> GetListAsync<T>(string path, CancellationToken ct)
    {
        using var response = await SendAsync(HttpMethod.Get, path, null, ct);
        response.EnsureSuccessStatusCode();
        var envelope = await response.Content.ReadFromJsonAsync<ListResponse<T>>(_jsonOptions, ct);
        return envelope?.Data;
    }

    /// <summary>Send a request, renewing the session once if it has expired.</summary>
    private async Task<HttpResponseMessage> SendAsync(HttpMethod method, string path, object? body, CancellationToken ct)
    {
        var response = await SendOnceAsync(method, path, body, ct);
        if (response.StatusCode == HttpStatusCode.Unauthorized && await RenewAsync(ct))
        {
            response.Dispose();
            response = await SendOnceAsync(method, path, body, ct);
        }

        return response;
    }

    private Task<HttpResponseMessage> SendOnceAsync(HttpMethod method, string path, object? body, CancellationToken ct)
    {
        var request = new HttpRequestMessage(method, path);
        if (body is not null)
        {
            request.Content = JsonContent.Create(body, body.GetType(), mediaType: null, _jsonOptions);
        }

        if (AccessToken is not null)
        {
            request.Headers.Authorization = new AuthenticationHeaderValue("Bearer", AccessToken);
        }

        return _http.SendAsync(request, ct);
    }

    private async Task<bool> RenewAsync(CancellationToken ct)
    {
        if (RefreshToken is null)
        {
            return false;
        }

        var body = new Dictionary<string, string> { ["refresh_token"] = RefreshToken };
        using var response = await _http.PostAsJsonAsync("/auth/refresh", body, ct);
        if (!response.IsSuccessStatusCode)
        {
            return false;
        }

        var result = await response.Content.ReadFromJsonAsync<LoginResult>(_jsonOptions, ct);
        if (result is null)
        {
            return false;
        }

        AccessToken = result.AccessToken;
        RefreshToken = result.RefreshToken;
        return true;
    }

    /// <summary>End the session on the server. Failure is fine: the tokens are dropped anyway.</summary>
    public async Task LogoutAsync()
    {
        var (access, refresh) = (AccessToken, RefreshToken);
        AccessToken = null;
        RefreshToken = null;
        if (access is null || refresh is null)
        {
            return;
        }

        try
        {
            using var request = new HttpRequestMessage(HttpMethod.Post, "/auth/logout")
            {
                Content = JsonContent.Create(new Dictionary<string, string> { ["refresh_token"] = refresh }),
            };
            request.Headers.Authorization = new AuthenticationHeaderValue("Bearer", access);
            using var _ = await _http.SendAsync(request);
        }
        catch (Exception ex) when (ex is HttpRequestException or TaskCanceledException)
        {
            // Offline: the session expires on its own.
        }
    }
}

public sealed class LoginResult
{
    [JsonPropertyName("access_token")]
    public string AccessToken { get; set; } = string.Empty;

    [JsonPropertyName("refresh_token")]
    public string RefreshToken { get; set; } = string.Empty;

    [JsonPropertyName("role")]
    public string Role { get; set; } = string.Empty;

    [JsonPropertyName("username")]
    public string Username { get; set; } = string.Empty;

    [JsonPropertyName("user_id")]
    public Guid UserId { get; set; }
}

public sealed class SyncPushResult
{
    [JsonPropertyName("accepted")]
    public int Accepted { get; set; }

    [JsonPropertyName("processed")]
    public int Processed { get; set; }

    [JsonPropertyName("skipped_duplicates")]
    public int SkippedDuplicates { get; set; }

    [JsonPropertyName("status")]
    public string Status { get; set; } = string.Empty;

    [JsonPropertyName("results")]
    public List<SyncEventResult> Results { get; set; } = new();
}

public sealed class SyncEventResult
{
    [JsonPropertyName("event_id")]
    public string EventId { get; set; } = string.Empty;

    /// <summary>processed, duplicate or failed.</summary>
    [JsonPropertyName("status")]
    public string Status { get; set; } = string.Empty;

    [JsonPropertyName("error")]
    public string? Error { get; set; }
}

public sealed class ProductDto
{
    [JsonPropertyName("id")]
    public Guid Id { get; set; }

    [JsonPropertyName("sku")]
    public string Sku { get; set; } = string.Empty;

    [JsonPropertyName("barcode")]
    public string? Barcode { get; set; }

    [JsonPropertyName("name")]
    public string Name { get; set; } = string.Empty;

    [JsonPropertyName("mrp")]
    public decimal Mrp { get; set; }

    [JsonPropertyName("cost_price")]
    public decimal CostPrice { get; set; }

    [JsonPropertyName("selling_price")]
    public decimal SellingPrice { get; set; }

    [JsonPropertyName("gst_rate")]
    public decimal GstRate { get; set; }

    [JsonPropertyName("stock_quantity")]
    public decimal StockQuantity { get; set; } // the server sends 100.0, never 100

    [JsonPropertyName("is_weighted")]
    public bool IsWeighted { get; set; }

    [JsonPropertyName("hsn_code")]
    public string? HsnCode { get; set; }

    [JsonPropertyName("is_active")]
    public bool IsActive { get; set; }
}

public sealed class ProductBarcodeDto
{
    [JsonPropertyName("id")]
    public Guid Id { get; set; }

    [JsonPropertyName("product_id")]
    public Guid ProductId { get; set; }

    [JsonPropertyName("barcode")]
    public string Barcode { get; set; } = string.Empty;

    [JsonPropertyName("barcode_type")]
    public string BarcodeType { get; set; } = "EAN13";

    [JsonPropertyName("is_primary")]
    public bool IsPrimary { get; set; }
}

public sealed class ListResponse<T>
{
    [JsonPropertyName("success")]
    public bool Success { get; set; }

    [JsonPropertyName("data")]
    public List<T> Data { get; set; } = new();

    [JsonPropertyName("count")]
    public int? Count { get; set; }
}
