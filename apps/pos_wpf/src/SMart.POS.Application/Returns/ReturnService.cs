using System.Text.Json;
using SMart.POS.Domain.Entities;
using SMart.POS.LocalDatabase.Repositories;

namespace SMart.POS.Application.Returns;

public sealed class ReturnService
{
    private readonly IProductRepository _products;
    private readonly ISyncQueueRepository _syncQueue;
    private readonly IPosConfigRepository _config;

    public ReturnService(
        IProductRepository products,
        ISyncQueueRepository syncQueue,
        IPosConfigRepository config)
    {
        _products = products;
        _syncQueue = syncQueue;
        _config = config;
    }

    public async Task<decimal> ProcessDirectReturnAsync(
        Product product,
        decimal quantity,
        Guid cashierId,
        decimal refundAmount,
        string? reason = null,
        CancellationToken ct = default)
    {
        if (quantity <= 0)
        {
            throw new InvalidOperationException("Return quantity must be greater than zero.");
        }

        var config = await _config.LoadAsync(ct);
        var returnId = Guid.NewGuid();
        var newStock = await _products.AdjustStockAsync(product.Id, quantity, ct);

        var payload = new Dictionary<string, object?>
        {
            ["return_id"] = returnId,
            ["product_id"] = product.Id,
            ["sku"] = product.Sku,
            ["product_name"] = product.Name,
            ["quantity"] = quantity,
            ["unit_price"] = product.SellingPrice,
            ["cashier_id"] = cashierId,
            ["refund_amount"] = refundAmount,
            ["refund_method"] = "CASH",
            ["reason"] = reason ?? string.Empty,
        };

        try
        {
            await _syncQueue.EnqueueAsync(new SyncQueueItem
            {
                EventId = returnId.ToString("N"),
                DeviceId = config.TerminalId.ToString(),
                EventType = "DIRECT_RETURN",
                PayloadJson = JsonSerializer.Serialize(payload),
                OccurredAt = DateTimeOffset.Now,
            }, ct);
        }
        catch
        {
            await _products.AdjustStockAsync(product.Id, -quantity, ct);
            throw;
        }

        return newStock;
    }
}
