using SMart.POS.Domain.Entities;

namespace SMart.POS.LocalDatabase.Repositories;

public interface IProductRepository
{
    Task<Product?> GetByBarcodeAsync(string barcode, CancellationToken ct = default);
    Task<List<Product>> SearchAsync(string query, int limit = 50, CancellationToken ct = default);
    Task<List<Product>> GetAllAsync(CancellationToken ct = default);
    Task UpsertManyAsync(IEnumerable<Product> products, CancellationToken ct = default);
    Task<decimal> AdjustStockAsync(Guid productId, decimal quantityChange, CancellationToken ct = default);
    Task UpsertBarcodesAsync(IEnumerable<ProductBarcode> barcodes, CancellationToken ct = default);
    Task ClearBarcodesAsync(CancellationToken ct = default);
}

public record ProductBarcode(Guid Id, Guid ProductId, string Barcode, string BarcodeType, bool IsPrimary);

public interface ISaleRepository
{
    /// <summary>Store a bill, queue it for upload, take its stock and advance the bill serial — atomically.</summary>
    Task SaveAsync(Sale sale, PosConfig config, SyncQueueItem upload, CancellationToken ct = default);
    Task<Sale?> GetByBillNoAsync(string billNo, CancellationToken ct = default);
    Task<List<Sale>> GetRecentAsync(int limit = 20, CancellationToken ct = default);
    Task<List<SaleItem>> GetItemsAsync(Guid saleId, CancellationToken ct = default);
}

public interface ISyncQueueRepository
{
    Task EnqueueAsync(SyncQueueItem item, CancellationToken ct = default);
    Task<List<SyncQueueItem>> GetPendingAsync(int limit = 100, CancellationToken ct = default);
    Task MarkSyncedAsync(long id, CancellationToken ct = default);
    Task MarkFailedAsync(long id, string error, CancellationToken ct = default);
    Task<int> PendingCountAsync(CancellationToken ct = default);
}

public interface IHeldBillRepository
{
    Task<List<HeldBillRecord>> GetAllAsync(CancellationToken ct = default);
    Task SaveAsync(HeldBillRecord bill, CancellationToken ct = default);
    Task DeleteAsync(Guid id, CancellationToken ct = default);
}

public sealed record HeldLine(string Sku, decimal Quantity, decimal Discount);

public sealed record HeldCart(string Phone, string Method, List<HeldLine> Lines);

public sealed record HeldBillRecord(Guid Id, string Label, HeldCart Cart, DateTimeOffset CreatedAt);

public interface IOfflineLoginRepository
{
    Task SaveAsync(OfflineLogin login, CancellationToken ct = default);
    Task<OfflineLogin?> GetAsync(string username, CancellationToken ct = default);
    Task DeleteAsync(string username, CancellationToken ct = default);
}

/// <summary>What the counter remembers about a user who signed in online before.</summary>
public sealed record OfflineLogin(string Username, Guid UserId, string Role, string PasswordHash, DateTimeOffset VerifiedAt);

public interface IPosConfigRepository
{
    Task<PosConfig> LoadAsync(CancellationToken ct = default);
    Task SaveAsync(PosConfig config, CancellationToken ct = default);
}
