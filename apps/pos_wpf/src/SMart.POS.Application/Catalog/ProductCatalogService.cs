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
}