using SMart.POS.Domain.Entities;

namespace SMart.POS.LocalDatabase.Repositories;

public interface IProductRepository
{
    Task<Product?> GetByBarcodeAsync(string barcode, CancellationToken ct = default);
    Task<Product?> GetBySkuAsync(string sku, CancellationToken ct = default);
    Task<List<Product>> SearchAsync(string query, int limit = 50, CancellationToken ct = default);
    Task<List<Product>> GetAllAsync(CancellationToken ct = default);
    Task UpsertAsync(Product product, CancellationToken ct = default);
    Task UpsertManyAsync(IEnumerable<Product> products, CancellationToken ct = default);
    Task ClearAsync(CancellationToken ct = default);
    Task<int> AdjustStockAsync(Guid productId, int quantityChange, CancellationToken ct = default);
    Task UpsertBarcodesAsync(IEnumerable<ProductBarcode> barcodes, CancellationToken ct = default);
    Task ClearBarcodesAsync(CancellationToken ct = default);
}

public record ProductBarcode(Guid Id, Guid ProductId, string Barcode, string BarcodeType, bool IsPrimary);

public interface ISaleRepository
{
    Task SaveAsync(Sale sale, CancellationToken ct = default);
    Task<List<Sale>> GetPendingSyncAsync(CancellationToken ct = default);
    Task MarkSyncedAsync(Guid saleId, CancellationToken ct = default);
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

public interface IPosConfigRepository
{
    Task<PosConfig> LoadAsync(CancellationToken ct = default);
    Task SaveAsync(PosConfig config, CancellationToken ct = default);
}
