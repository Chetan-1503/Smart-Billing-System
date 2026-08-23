using Microsoft.Data.Sqlite;
using SMart.POS.Domain.Entities;
using System.Text.Json;

namespace SMart.POS.LocalDatabase.Repositories;

public sealed class SaleRepository : ISaleRepository
{
    private readonly SqliteConnectionFactory _factory;

    public SaleRepository(SqliteConnectionFactory factory) => _factory = factory;

    public async Task SaveAsync(Sale sale, CancellationToken ct = default)
    {
        using var connection = _factory.CreateConnection();
        using var transaction = connection.BeginTransaction();

        using (var command = connection.CreateCommand())
        {
            command.Transaction = transaction;
            command.CommandText = """
                INSERT INTO sales (
                    id, bill_no, counter_id, cashier_id, customer_name, customer_phone,
                    subtotal, taxable_amount, cgst_amount, sgst_amount, discount_amount,
                    grand_total, payment_split_json, created_at, status
                )
                VALUES ($id, $bill, $counter, $cashier, $customer, $phone,
                        $subtotal, $taxable, $cgst, $sgst, $discount,
                        $grand, $split, $created, $status)
                """;
            command.Parameters.AddWithValue("$id", sale.Id.ToString());
            command.Parameters.AddWithValue("$bill", sale.BillNo);
            command.Parameters.AddWithValue("$counter", sale.CounterId);
            command.Parameters.AddWithValue("$cashier", sale.CashierId.ToString());
            command.Parameters.AddWithValue("$customer", (object?)sale.CustomerName ?? DBNull.Value);
            command.Parameters.AddWithValue("$phone", (object?)sale.CustomerPhone ?? DBNull.Value);
            command.Parameters.AddWithValue("$subtotal", sale.Subtotal);
            command.Parameters.AddWithValue("$taxable", sale.TaxableAmount);
            command.Parameters.AddWithValue("$cgst", sale.CgstAmount);
            command.Parameters.AddWithValue("$sgst", sale.SgstAmount);
            command.Parameters.AddWithValue("$discount", sale.DiscountAmount);
            command.Parameters.AddWithValue("$grand", sale.GrandTotal);
            command.Parameters.AddWithValue("$split", JsonSerializer.Serialize(sale.PaymentSplit.ToJson()));
            command.Parameters.AddWithValue("$created", sale.CreatedAt.ToUniversalTime().ToString("O"));
            command.Parameters.AddWithValue("$status", sale.Status.ToString());
            await command.ExecuteNonQueryAsync(ct);
        }

        foreach (var item in sale.Items)
        {
            using var command = connection.CreateCommand();
            command.Transaction = transaction;
            command.CommandText = """
                INSERT INTO sale_items (
                    id, sale_id, sku, product_name, quantity, unit_price, discount_amount,
                    gst_rate, taxable_amount, cgst_amount, sgst_amount, line_total
                )
                VALUES ($id, $sale, $sku, $name, $qty, $price, $discount, $gst, $taxable, $cgst, $sgst, $line)
                """;
            command.Parameters.AddWithValue("$id", item.Id.ToString());
            command.Parameters.AddWithValue("$sale", sale.Id.ToString());
            command.Parameters.AddWithValue("$sku", item.Sku);
            command.Parameters.AddWithValue("$name", item.ProductName);
            command.Parameters.AddWithValue("$qty", item.Quantity);
            command.Parameters.AddWithValue("$price", item.UnitPrice);
            command.Parameters.AddWithValue("$discount", item.DiscountAmount);
            command.Parameters.AddWithValue("$gst", item.GstRate);
            command.Parameters.AddWithValue("$taxable", item.TaxableAmount);
            command.Parameters.AddWithValue("$cgst", item.CgstAmount);
            command.Parameters.AddWithValue("$sgst", item.SgstAmount);
            command.Parameters.AddWithValue("$line", item.LineTotal);
            await command.ExecuteNonQueryAsync(ct);
        }

        transaction.Commit();
    }

    public async Task<List<Sale>> GetPendingSyncAsync(CancellationToken ct = default)
    {
        var results = new List<Sale>();
        using var connection = _factory.CreateConnection();
        using var command = connection.CreateCommand();
        command.CommandText = """
            SELECT id, bill_no, counter_id, cashier_id, customer_name, customer_phone,
                   subtotal, taxable_amount, cgst_amount, sgst_amount, discount_amount,
                   grand_total, payment_split_json, created_at, status
            FROM sales WHERE status = 'PENDING_SYNC' ORDER BY created_at ASC
            """;

        using var reader = await command.ExecuteReaderAsync(ct);
        while (await reader.ReadAsync(ct))
        {
            results.Add(ReadSale(reader));
        }

        return results;
    }

    public async Task<List<Sale>> GetRecentAsync(int limit = 20, CancellationToken ct = default)
    {
        var results = new List<Sale>();
        using var connection = _factory.CreateConnection();
        using var command = connection.CreateCommand();
        command.CommandText = """
            SELECT id, bill_no, counter_id, cashier_id, customer_name, customer_phone,
                   subtotal, taxable_amount, cgst_amount, sgst_amount, discount_amount,
                   grand_total, payment_split_json, created_at, status
            FROM sales ORDER BY created_at DESC LIMIT $limit
            """;
        command.Parameters.AddWithValue("$limit", limit);

        using var reader = await command.ExecuteReaderAsync(ct);
        while (await reader.ReadAsync(ct))
        {
            results.Add(ReadSale(reader));
        }

        return results;
    }

    public async Task<List<SaleItem>> GetItemsAsync(Guid saleId, CancellationToken ct = default)
    {
        var results = new List<SaleItem>();
        using var connection = _factory.CreateConnection();
        using var command = connection.CreateCommand();
        command.CommandText = """
            SELECT id, sku, product_name, quantity, unit_price, discount_amount,
                   gst_rate, taxable_amount, cgst_amount, sgst_amount, line_total
            FROM sale_items WHERE sale_id = $sale ORDER BY rowid ASC
            """;
        command.Parameters.AddWithValue("$sale", saleId.ToString());

        using var reader = await command.ExecuteReaderAsync(ct);
        while (await reader.ReadAsync(ct))
        {
            results.Add(new SaleItem
            {
                Id = Guid.Parse(reader.GetString(0)),
                SaleId = saleId,
                Sku = reader.GetString(1),
                ProductName = reader.GetString(2),
                Quantity = reader.GetInt32(3),
                UnitPrice = reader.GetDecimal(4),
                DiscountAmount = reader.GetDecimal(5),
                GstRate = reader.GetDecimal(6),
                TaxableAmount = reader.GetDecimal(7),
                CgstAmount = reader.GetDecimal(8),
                SgstAmount = reader.GetDecimal(9),
                LineTotal = reader.GetDecimal(10),
            });
        }

        return results;
    }

    public async Task MarkSyncedAsync(Guid saleId, CancellationToken ct = default)    {
        using var connection = _factory.CreateConnection();
        using var command = connection.CreateCommand();
        command.CommandText = "UPDATE sales SET status = 'SYNCED' WHERE id = $id";
        command.Parameters.AddWithValue("$id", saleId.ToString());
        await command.ExecuteNonQueryAsync(ct);
    }

    public async Task<Sale?> GetByBillNoAsync(string billNo, CancellationToken ct = default)
    {
        using var connection = _factory.CreateConnection();
        using var command = connection.CreateCommand();
        command.CommandText = """
            SELECT id, bill_no, counter_id, cashier_id, customer_name, customer_phone,
                   subtotal, taxable_amount, cgst_amount, sgst_amount, discount_amount,
                   grand_total, payment_split_json, created_at, status
            FROM sales WHERE bill_no = $bill
            """;
        command.Parameters.AddWithValue("$bill", billNo);

        using var reader = await command.ExecuteReaderAsync(ct);
        if (!await reader.ReadAsync(ct))
        {
            return null;
        }

        var sale = ReadSale(reader);
        return sale;
    }

    private static Sale ReadSale(SqliteDataReader reader)
    {
        var splitJson = reader.GetString(12);
        var split = new PaymentSplit();
        try
        {
            using var doc = JsonDocument.Parse(splitJson);
            var root = doc.RootElement;
            split = new PaymentSplit(
                GetDecimal(root, "cash"),
                GetDecimal(root, "card"),
                GetDecimal(root, "upi"),
                GetDecimal(root, "credit")
            );
        }
        catch (JsonException)
        {
            // Fall back to empty split
        }

        return new Sale
        {
            Id = Guid.Parse(reader.GetString(0)),
            BillNo = reader.GetString(1),
            CounterId = reader.GetString(2),
            CashierId = Guid.Parse(reader.GetString(3)),
            CustomerName = reader.IsDBNull(4) ? null : reader.GetString(4),
            CustomerPhone = reader.IsDBNull(5) ? null : reader.GetString(5),
            Subtotal = reader.GetDecimal(6),
            TaxableAmount = reader.GetDecimal(7),
            CgstAmount = reader.GetDecimal(8),
            SgstAmount = reader.GetDecimal(9),
            DiscountAmount = reader.GetDecimal(10),
            GrandTotal = reader.GetDecimal(11),
            PaymentSplit = split,
            CreatedAt = DateTimeOffset.Parse(reader.GetString(13)),
            Status = Enum.Parse<SaleStatus>(reader.GetString(14)),
        };
    }

    private static decimal GetDecimal(JsonElement root, string property) =>
        root.TryGetProperty(property, out var value) && value.TryGetDecimal(out var d) ? d : 0m;
}