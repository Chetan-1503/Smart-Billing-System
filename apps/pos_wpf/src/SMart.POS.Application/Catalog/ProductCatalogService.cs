using SMart.POS.Domain.Entities;
using SMart.POS.LocalDatabase.Repositories;

namespace SMart.POS.Application.Catalog;

public sealed class ProductCatalogService
{
    private readonly IProductRepository _products;

    public ProductCatalogService(IProductRepository products) => _products = products;

    public async Task<Product?> FindByBarcodeAsync(string barcode, CancellationToken ct = default)
    {
        if (string.IsNullOrWhiteSpace(barcode))
        {
            return null;
        }

        return await _products.GetByBarcodeAsync(barcode.Trim(), ct);
    }

    public async Task<IReadOnlyList<Product>> SearchAsync(string query, int limit = 50, CancellationToken ct = default)
    {
        if (string.IsNullOrWhiteSpace(query))
        {
            return await _products.GetAllAsync(ct);
        }

        return await _products.SearchAsync(query.Trim(), limit, ct);
    }

    public async Task<IReadOnlyList<Product>> GetAllAsync(CancellationToken ct = default) =>
        await _products.GetAllAsync(ct);

    public async Task SyncFromServerAsync(IEnumerable<Product> serverProducts, CancellationToken ct = default)
    {
        var products = serverProducts.Select(p => new Product
        {
            Id = p.Id,
            Sku = p.Sku,
            Barcode = p.Barcode ?? p.Sku,
            Name = p.Name,
            Mrp = p.Mrp,
            CostPrice = p.CostPrice,
            SellingPrice = p.SellingPrice,
            GstRate = p.GstRate,
            StockQuantity = p.StockQuantity,
            IsActive = p.IsActive,
        });

        await _products.UpsertManyAsync(products, ct);
    }
}