namespace SMart.POS.Domain.Entities;

public sealed class SaleItem
{
    public Guid Id { get; set; } = Guid.NewGuid();
    public Guid SaleId { get; set; }
    public string Sku { get; set; } = string.Empty;
    public string ProductName { get; set; } = string.Empty;
    public decimal Quantity { get; set; }
    public decimal UnitPrice { get; set; }
    public decimal DiscountAmount { get; set; }
    public decimal GstRate { get; set; }
    public decimal TaxableAmount { get; set; }
    public decimal CgstAmount { get; set; }
    public decimal SgstAmount { get; set; }
    public decimal LineTotal { get; set; }

    public Dictionary<string, object> ToSyncPayload() => new()
    {
        ["sku"] = Sku,
        ["name"] = ProductName,
        ["quantity"] = Quantity,
        ["unit_price"] = UnitPrice,
        ["discount_amount"] = DiscountAmount,
        ["gst_rate"] = GstRate,
        ["taxable_amount"] = TaxableAmount,
        ["cgst_amount"] = CgstAmount,
        ["sgst_amount"] = SgstAmount,
        ["line_total"] = LineTotal,
    };
}
