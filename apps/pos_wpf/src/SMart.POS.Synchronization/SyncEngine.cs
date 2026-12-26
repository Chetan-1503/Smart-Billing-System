using System.Text.Json;
using SMart.POS.Domain.Entities;
using SMart.POS.LocalDatabase.Repositories;
using SMart.POS.Networking;

namespace SMart.POS.Synchronization;

public sealed class SyncEngine
{
    private readonly ISyncQueueRepository _syncQueue;
    private readonly IProductRepository _products;
    private readonly IPosConfigRepository _config;
    private readonly ApiClient _api;
    private readonly CancellationTokenSource _cts = new();
    private readonly TimeSpan _pushInterval = TimeSpan.FromSeconds(10);
    private readonly TimeSpan _catalogInterval = TimeSpan.FromMinutes(5);
    private Task? _loop;

    public SyncEngine(
        ISyncQueueRepository syncQueue,
        IProductRepository products,
        IPosConfigRepository config,
        ApiClient api)
    {
        _syncQueue = syncQueue;
        _products = products;
        _config = config;
        _api = api;
    }

    public event EventHandler<string>? StatusChanged;

    /// <summary>Signs in again after an offline login, once the server is reachable.</summary>
    public Func<CancellationToken, Task<bool>>? Reconnect { get; set; }

    private async Task<bool> TryReconnectAsync(CancellationToken ct) =>
        Reconnect is not null && await Reconnect(ct);

    public bool IsRunning { get; private set; }

    public void Start()
    {
        if (IsRunning)
        {
            return;
        }

        IsRunning = true;
        _loop = Task.Run(() => RunLoopAsync(_cts.Token));
    }

    public void Stop()
    {
        _cts.Cancel();
        IsRunning = false;
    }

    private async Task RunLoopAsync(CancellationToken ct)
    {
        var lastCatalogSync = DateTimeOffset.MinValue;

        while (!ct.IsCancellationRequested)
        {
            try
            {
                if (_api.AccessToken is null && !await TryReconnectAsync(ct))
                {
                    await Task.Delay(_pushInterval, ct);
                    continue;
                }

                await PushPendingAsync(ct);

                if (DateTimeOffset.UtcNow - lastCatalogSync > _catalogInterval)
                {
                    await PullCatalogAsync(ct);
                    lastCatalogSync = DateTimeOffset.UtcNow;
                }
            }
            catch (OperationCanceledException)
            {
                break;
            }
            catch (Exception ex)
            {
                StatusChanged?.Invoke(this, $"Sync error: {ex.Message}");
            }

            try
            {
                await Task.Delay(_pushInterval, ct);
            }
            catch (OperationCanceledException)
            {
                break;
            }
        }
    }

    public async Task PushPendingAsync(CancellationToken ct)
    {
        var pending = await _syncQueue.GetPendingAsync(limit: 50, ct);
        if (pending.Count == 0)
        {
            return;
        }

        var events = pending.Select(ToEnvelope).ToList();
        StatusChanged?.Invoke(this, $"Pushing {events.Count} pending event(s)...");

        var result = await _api.PushSyncEventsAsync(events, ct);
        if (result is null)
        {
            return;
        }

        // Forget only what the server confirms it has stored. Anything else
        // stays queued and is sent again.
        var outcomes = result.Results.ToDictionary(r => r.EventId);
        var failed = 0;
        foreach (var item in pending)
        {
            if (outcomes.TryGetValue(item.EventId, out var outcome) && outcome.Status is ("processed" or "duplicate"))
            {
                await _syncQueue.MarkSyncedAsync(item.Id, ct);
            }
            else
            {
                failed++;
                await _syncQueue.MarkFailedAsync(item.Id, outcome?.Error ?? "No confirmation from server", ct);
            }
        }

        StatusChanged?.Invoke(this, failed == 0
            ? $"Synced {pending.Count} event(s)."
            : $"{failed} of {pending.Count} event(s) not accepted yet — will retry.");
    }

    public async Task PullCatalogAsync(CancellationToken ct)
    {
        var dtoProducts = await _api.FetchProductsAsync(ct);
        if (dtoProducts is null || dtoProducts.Count == 0)
        {
            return;
        }

        var products = dtoProducts.Select(p => new Product
        {
            Id = p.Id,
            Sku = p.Sku,
            Barcode = string.IsNullOrEmpty(p.Barcode) ? p.Sku : p.Barcode,
            Name = p.Name,
            Mrp = p.Mrp,
            CostPrice = p.CostPrice,
            SellingPrice = p.SellingPrice > 0 ? p.SellingPrice : p.Mrp,
            GstRate = p.GstRate,
            StockQuantity = p.StockQuantity,
            IsActive = p.IsActive,
            IsWeighted = p.IsWeighted,
            HsnCode = p.HsnCode ?? string.Empty,
        }).ToList();

        await _products.UpsertManyAsync(products, ct);
        StatusChanged?.Invoke(this, $"Catalog updated: {products.Count} products.");

        // Also pull barcodes so multi-barcode search works offline.
        var dtoBarcodes = await _api.FetchBarcodesAsync(ct);
        if (dtoBarcodes is not null && dtoBarcodes.Count > 0)
        {
            var barcodes = dtoBarcodes.Select(b => new ProductBarcode(
                b.Id, b.ProductId, b.Barcode,
                string.IsNullOrEmpty(b.BarcodeType) ? "EAN13" : b.BarcodeType,
                b.IsPrimary)).ToList();
            await _products.ClearBarcodesAsync(ct);
            await _products.UpsertBarcodesAsync(barcodes, ct);
            StatusChanged?.Invoke(this, $"Barcodes synced: {barcodes.Count} barcode(s).");
        }
    }

    private static Dictionary<string, object> ToEnvelope(SyncQueueItem item)
    {
        object? payload = item.PayloadJson;
        try
        {
            using var doc = JsonDocument.Parse(item.PayloadJson);
            payload = doc.RootElement.Clone();
        }
        catch (JsonException)
        {
            // Keep as string if not valid JSON.
        }

        return new Dictionary<string, object>
        {
            ["event_id"] = item.EventId,
            ["device_id"] = item.DeviceId,
            ["event_type"] = item.EventType,
            ["payload"] = payload,
            ["occurred_at"] = item.OccurredAt.ToUniversalTime().ToString("O"),
        };
    }
}
