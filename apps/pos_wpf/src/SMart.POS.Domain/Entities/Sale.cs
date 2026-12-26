namespace SMart.POS.Domain.Entities;

public sealed class Sale
{
    public Guid Id { get; set; } = Guid.NewGuid();
    public string BillNo { get; set; } = string.Empty;
    public string CounterId { get; set; } = string.Empty;
    public Guid CashierId { get; set; }
    public string? CustomerName { get; set; }
    public string? CustomerPhone { get; set; }
    public decimal Subtotal { get; set; }
    public decimal TaxableAmount { get; set; }
    public decimal CgstAmount { get; set; }
    public decimal SgstAmount { get; set; }
    public decimal DiscountAmount { get; set; }
    public decimal GrandTotal { get; set; }
    public PaymentSplit PaymentSplit { get; set; } = new();
    public DateTimeOffset CreatedAt { get; set; } = DateTimeOffset.Now;
    public SaleStatus Status { get; set; } = SaleStatus.PENDING_SYNC;
    public List<SaleItem> Items { get; set; } = new();

    public Dictionary<string, object> ToSyncPayload()
    {
        var payload = new Dictionary<string, object>
        {
            ["bill_no"] = BillNo,
            ["device_id"] = CounterId,
            ["cashier_id"] = CashierId,
            ["customer_name"] = CustomerName ?? "",
            ["customer_phone"] = CustomerPhone ?? "",
            ["subtotal"] = Subtotal,
            ["discount_amount"] = DiscountAmount,
            ["taxable_amount"] = TaxableAmount,
            ["cgst_amount"] = CgstAmount,
            ["sgst_amount"] = SgstAmount,
            ["grand_total"] = GrandTotal,
            ["payment_split"] = PaymentSplit.ToJson(),
            ["items"] = Items.Select(i => i.ToSyncPayload()).ToList(),
        };

        return payload;
    }
}

public enum SaleStatus
{
    PENDING_SYNC,
    SYNCED,
    CANCELLED,
}
