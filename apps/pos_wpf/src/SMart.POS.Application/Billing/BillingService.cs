using System.Text.Json;
using SMart.POS.Application.Cart;
using SMart.POS.Domain;
using SMart.POS.Domain.Entities;
using SMart.POS.Hardware;
using SMart.POS.Hardware.Printing;
using SMart.POS.LocalDatabase.Repositories;

namespace SMart.POS.Application.Billing;

public sealed class BillingService
{
    private readonly CartService _cart;
    private readonly ISaleRepository _sales;
    private readonly IPosConfigRepository _config;
    private readonly IReceiptPrinter _printer;
    private readonly ICashDrawer _cashDrawer;
    private readonly ILabelPrinter _labelPrinter;
    private readonly ICustomerDisplay _display;

    public BillingService(
        CartService cart,
        ISaleRepository sales,
        IPosConfigRepository config,
        IReceiptPrinter printer,
        ICashDrawer cashDrawer,
        ILabelPrinter labelPrinter,
        ICustomerDisplay display)
    {
        _cart = cart;
        _sales = sales;
        _config = config;
        _printer = printer;
        _cashDrawer = cashDrawer;
        _labelPrinter = labelPrinter;
        _display = display;
    }

    /// <summary>Most recent bills saved on this counter (for the Recent Bills dialog).</summary>
    public Task<List<Sale>> GetRecentSalesAsync(int limit = 20, CancellationToken ct = default) =>
        _sales.GetRecentAsync(limit, ct);

    public async Task<Sale> CompleteSaleAsync(
        PaymentSplit payment,
        Guid cashierId,
        string? customerName = null,
        string? customerPhone = null,
        bool printReceipt = true,
        CancellationToken ct = default)
    {
        if (_cart.IsEmpty)
        {
            throw new InvalidOperationException("Cart is empty.");
        }

        if (payment.TotalPaid <= 0m)
        {
            throw new InvalidOperationException("No payment tendered.");
        }

        var config = await _config.LoadAsync(ct);
        var now = DateTimeOffset.Now;
        var series = BillNumber.FinancialYear(now);
        if (config.BillSeries != series)
        {
            config.BillSeries = series;
            config.NextBillNumber = 1;
        }

        var sale = BuildSale(config, payment, cashierId, customerName, customerPhone, now);

        // The bill, its place in the upload queue, the stock it used and the
        // next serial are saved together. A power cut can never leave a bill
        // that is not queued, or hand out the same number twice.
        config.NextBillNumber += 1;
        await _sales.SaveAsync(sale, config, new SyncQueueItem
        {
            EventId = sale.Id.ToString("N"),
            DeviceId = config.TerminalId.ToString(),
            EventType = "SALE_CREATED",
            PayloadJson = JsonSerializer.Serialize(sale.ToSyncPayload()),
            OccurredAt = sale.CreatedAt,
        }, ct);

        _cart.Clear();

        if (printReceipt)
        {
            await TryPrintReceiptAsync(sale, config, ct);
        }
        await TryOpenDrawerAsync(ct);
        await TryShowTotalAsync(sale.GrandTotal, ct);

        return sale;
    }

    public async Task PrintReceiptAsync(Sale sale, CancellationToken ct = default)
    {
        var config = await _config.LoadAsync(ct);
        await TryPrintReceiptAsync(sale, config, ct);
    }

    /// <summary>
    /// Reprints a saved bill (F7 recent-bill print). Loads the line items from
    /// local storage first, then emits the same ESC/POS receipt as a live sale.
    /// Returns false when no printer is configured / printing failed.
    /// </summary>
    public async Task<bool> ReprintReceiptAsync(Sale sale, CancellationToken ct = default)
    {
        if (_printer is NullReceiptPrinter)
        {
            return false;
        }

        sale.Items = await _sales.GetItemsAsync(sale.Id, ct);
        var config = await _config.LoadAsync(ct);

        try
        {
            await _printer.PrintRawAsync(
                EscPosBuilder.BuildReceiptBytes(EscPosBuilder.BuildReceiptText(sale, config, sale.Items)), ct);
            return true;
        }
        catch
        {
            return false;
        }
    }

    private Sale BuildSale(
        PosConfig config,
        PaymentSplit payment,
        Guid cashierId,
        string? customerName,
        string? customerPhone,
        DateTimeOffset now)
    {
        var sale = new Sale
        {
            Id = Guid.NewGuid(),
            BillNo = BillNumber.Format(config.TerminalCode, now, config.NextBillNumber),
            CounterId = config.TerminalCode,
            CashierId = cashierId,
            CustomerName = customerName,
            CustomerPhone = customerPhone,
            CreatedAt = now,
            Status = SaleStatus.PENDING_SYNC,
            PaymentSplit = payment,
        };

        decimal subtotal = 0m, taxable = 0m, cgst = 0m, sgst = 0m, discount = 0m;

        foreach (var item in _cart.Items)
        {
            subtotal += item.GrossSubtotal;
            taxable += item.TaxableAmount;
            cgst += item.CgstAmount;
            sgst += item.SgstAmount;
            discount += item.TotalDiscount;

            sale.Items.Add(new SaleItem
            {
                SaleId = sale.Id,
                Sku = item.Product.Sku,
                ProductName = item.Product.Name,
                Quantity = item.Quantity,
                UnitPrice = item.Product.SellingPrice,
                DiscountAmount = item.DiscountAmount,
                GstRate = item.Product.GstRate,
                TaxableAmount = item.TaxableAmount,
                CgstAmount = item.CgstAmount,
                SgstAmount = item.SgstAmount,
                LineTotal = item.LineTotal,
            });
        }

        sale.Subtotal = subtotal;
        sale.DiscountAmount = discount;
        sale.TaxableAmount = taxable;
        sale.CgstAmount = cgst;
        sale.SgstAmount = sgst;
        sale.GrandTotal = sale.TaxableAmount + sale.CgstAmount + sale.SgstAmount;

        return sale;
    }

    private async Task TryPrintReceiptAsync(Sale sale, PosConfig config, CancellationToken ct)
    {
        try
        {
            var text = EscPosBuilder.BuildReceiptText(sale, config, sale.Items);
            await _printer.PrintRawAsync(EscPosBuilder.BuildReceiptBytes(text), ct);
        }
        catch
        {
            // Printing must never block billing.
        }
    }

    private async Task TryOpenDrawerAsync(CancellationToken ct)
    {
        try
        {
            await _cashDrawer.OpenAsync(ct);
        }
        catch
        {
            // Ignore drawer failures.
        }
    }

    private async Task TryShowTotalAsync(decimal total, CancellationToken ct)
    {
        try
        {
            await _display.ShowTotalAsync(total, ct);
        }
        catch
        {
            // Ignore display failures.
        }
    }
}
