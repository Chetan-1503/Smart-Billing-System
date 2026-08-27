using Microsoft.Data.Sqlite;
using SMart.POS.Domain.Entities;
using SMart.POS.LocalDatabase.Repositories;

namespace SMart.POS.LocalDatabase.Repositories;

public sealed class ProductRepository : IProductRepository
{
    private readonly SqliteConnectionFactory _factory;

    public ProductRepository(SqliteConnectionFactory factory) => _factory = factory;

    private static Product Read(SqliteDataReader reader) => new()
    {
        Id = Guid.Parse(reader.GetString(0)),
        Sku = reader.GetString(1),
        Barcode = reader.GetString(2),
        Name = reader.GetString(3),
        Mrp = reader.GetDecimal(4),
        CostPrice = reader.GetDecimal(5),
        SellingPrice = reader.GetDecimal(6),
        GstRate = reader.GetDecimal(7),
        StockQuantity = reader.GetInt32(8),
        IsActive = reader.GetInt32(9) == 1,
    };

    public async Task<Product?> GetByBarcodeAsync(string barcode, CancellationToken ct = default)
    {
        using var connection = _factory.CreateConnection();
        using var command = connection.CreateCommand();
        command.CommandText = """
            SELECT p.id, p.sku, p.barcode, p.name, p.mrp, p.cost_price, p.selling_price,
                   p.gst_rate, p.stock_quantity, p.is_active
            FROM products p
            LEFT JOIN product_barcodes pb ON pb.product_id = p.id
            WHERE p.barcode = $barcode OR pb.barcode = $barcode
            ORDER BY pb.is_primary DESC
            LIMIT 1
            """;
        command.Parameters.AddWithValue("$barcode", barcode);

        using var reader = await command.ExecuteReaderAsync(ct);
        return await reader.ReadAsync(ct) ? Read(reader) : null;
    }

    public async Task<Product?> GetBySkuAsync(string sku, CancellationToken ct = default)
    {
        using var connection = _factory.CreateConnection();
        using var command = connection.CreateCommand();
        command.CommandText = """
            SELECT id, sku, barcode, name, mrp, cost_price, selling_price, gst_rate, stock_quantity, is_active
            FROM products WHERE sku = $sku
            """;
        command.Parameters.AddWithValue("$sku", sku);

        using var reader = await command.ExecuteReaderAsync(ct);
        return await reader.ReadAsync(ct) ? Read(reader) : null;
    }

    public async Task<List<Product>> SearchAsync(string query, int limit = 50, CancellationToken ct = default)
    {
        var results = new List<Product>();
        using var connection = _factory.CreateConnection();
        using var command = connection.CreateCommand();
        command.CommandText = """
            SELECT DISTINCT p.id, p.sku, p.barcode, p.name, p.mrp, p.cost_price, p.selling_price, p.gst_rate, p.stock_quantity, p.is_active
            FROM products p
            LEFT JOIN product_barcodes pb ON pb.product_id = p.id
            WHERE p.is_active = 1
              AND (p.name LIKE $q OR p.sku LIKE $q OR p.barcode LIKE $q OR pb.barcode LIKE $q)
            ORDER BY p.name ASC
            LIMIT $limit
            """;
        command.Parameters.AddWithValue("$q", $"%{query}%");
        command.Parameters.AddWithValue("$limit", limit);

        using var reader = await command.ExecuteReaderAsync(ct);
        while (await reader.ReadAsync(ct))
        {
            results.Add(Read(reader));
        }

        return results;
    }

    public async Task<List<Product>> GetAllAsync(CancellationToken ct = default)
    {
        var results = new List<Product>();
        using var connection = _factory.CreateConnection();
        using var command = connection.CreateCommand();
        command.CommandText = """
            SELECT id, sku, barcode, name, mrp, cost_price, selling_price, gst_rate, stock_quantity, is_active
            FROM products WHERE is_active = 1 ORDER BY name ASC
            """;

        using var reader = await command.ExecuteReaderAsync(ct);
        while (await reader.ReadAsync(ct))
        {
            results.Add(Read(reader));
        }

        return results;
    }

    public async Task UpsertAsync(Product product, CancellationToken ct = default)
    {
        using var connection = _factory.CreateConnection();
        using var command = connection.CreateCommand();
        command.CommandText = """
            INSERT INTO products (id, sku, barcode, name, mrp, cost_price, selling_price, gst_rate, stock_quantity, is_active)
            VALUES ($id, $sku, $barcode, $name, $mrp, $cost, $sell, $gst, $stock, $active)
            ON CONFLICT(id) DO UPDATE SET
                sku = excluded.sku,
                barcode = excluded.barcode,
                name = excluded.name,
                mrp = excluded.mrp,
                cost_price = excluded.cost_price,
                selling_price = excluded.selling_price,
                gst_rate = excluded.gst_rate,
                stock_quantity = excluded.stock_quantity,
                is_active = excluded.is_active
            """;
        AddParameters(command, product);
        await command.ExecuteNonQueryAsync(ct);
    }

    public async Task UpsertManyAsync(IEnumerable<Product> products, CancellationToken ct = default)
    {
        using var connection = _factory.CreateConnection();
        using var transaction = connection.BeginTransaction();
        foreach (var product in products)
        {
            using var command = connection.CreateCommand();
            command.Transaction = transaction;
            command.CommandText = """
                INSERT INTO products (id, sku, barcode, name, mrp, cost_price, selling_price, gst_rate, stock_quantity, is_active)
                VALUES ($id, $sku, $barcode, $name, $mrp, $cost, $sell, $gst, $stock, $active)
                ON CONFLICT(id) DO UPDATE SET
                    sku = excluded.sku,
                    barcode = excluded.barcode,
                    name = excluded.name,
                    mrp = excluded.mrp,
                    cost_price = excluded.cost_price,
                    selling_price = excluded.selling_price,
                    gst_rate = excluded.gst_rate,
                    stock_quantity = excluded.stock_quantity,
                    is_active = excluded.is_active
                """;
            AddParameters(command, product);
            await command.ExecuteNonQueryAsync(ct);
        }

        transaction.Commit();
    }

    public async Task ClearAsync(CancellationToken ct = default)
    {
        using var connection = _factory.CreateConnection();
        using var command = connection.CreateCommand();
        command.CommandText = "DELETE FROM products";
        await command.ExecuteNonQueryAsync(ct);
    }

    public async Task<int> AdjustStockAsync(Guid productId, int quantityChange, CancellationToken ct = default)
    {
        using var connection = _factory.CreateConnection();
        using var command = connection.CreateCommand();
        command.CommandText = "UPDATE products SET stock_quantity = stock_quantity + $change WHERE id = $id RETURNING stock_quantity";
        command.Parameters.AddWithValue("$id", productId.ToString());
        command.Parameters.AddWithValue("$change", quantityChange);

        var result = await command.ExecuteScalarAsync(ct);
        if (result is null || result is DBNull)
        {
            throw new InvalidOperationException("Product no longer exists in the local catalog.");
        }

        return Convert.ToInt32(result);
    }

    public async Task UpsertBarcodesAsync(IEnumerable<ProductBarcode> barcodes, CancellationToken ct = default)
    {
        using var connection = _factory.CreateConnection();
        using var transaction = connection.BeginTransaction();
        foreach (var bc in barcodes)
        {
            using var command = connection.CreateCommand();
            command.Transaction = transaction;
            command.CommandText = """
                INSERT INTO product_barcodes (id, product_id, barcode, barcode_type, is_primary)
                VALUES ($id, $pid, $bc, $type, $primary)
                ON CONFLICT(id) DO UPDATE SET
                    product_id = excluded.product_id,
                    barcode = excluded.barcode,
                    barcode_type = excluded.barcode_type,
                    is_primary = excluded.is_primary
                """;
            command.Parameters.AddWithValue("$id", bc.Id.ToString());
            command.Parameters.AddWithValue("$pid", bc.ProductId.ToString());
            command.Parameters.AddWithValue("$bc", bc.Barcode);
            command.Parameters.AddWithValue("$type", bc.BarcodeType);
            command.Parameters.AddWithValue("$primary", bc.IsPrimary ? 1 : 0);
            await command.ExecuteNonQueryAsync(ct);
        }
        transaction.Commit();
    }

    public async Task ClearBarcodesAsync(CancellationToken ct = default)
    {
        using var connection = _factory.CreateConnection();
        using var command = connection.CreateCommand();
        command.CommandText = "DELETE FROM product_barcodes";
        await command.ExecuteNonQueryAsync(ct);
    }

    private static void AddParameters(SqliteCommand command, Product product)
    {
        command.Parameters.AddWithValue("$id", product.Id.ToString());
        command.Parameters.AddWithValue("$sku", product.Sku);
        command.Parameters.AddWithValue("$barcode", product.Barcode);
        command.Parameters.AddWithValue("$name", product.Name);
        command.Parameters.AddWithValue("$mrp", product.Mrp);
        command.Parameters.AddWithValue("$cost", product.CostPrice);
        command.Parameters.AddWithValue("$sell", product.SellingPrice);
        command.Parameters.AddWithValue("$gst", product.GstRate);
        command.Parameters.AddWithValue("$stock", product.StockQuantity);
        command.Parameters.AddWithValue("$active", product.IsActive ? 1 : 0);
    }
}
