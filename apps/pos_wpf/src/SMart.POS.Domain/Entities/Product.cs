namespace SMart.POS.Domain.Entities;

public sealed class Product
{
    public Guid Id { get; set; } = Guid.NewGuid();
    public string Sku { get; set; } = string.Empty;
    public string Barcode { get; set; } = string.Empty;
    public string Name { get; set; } = string.Empty;
    public decimal Mrp { get; set; }
    public decimal CostPrice { get; set; }
    public decimal SellingPrice { get; set; }
    public decimal GstRate { get; set; } = 18.0m;
    public decimal StockQuantity { get; set; }
    /// <summary>Sold loose by weight, so fractions such as 0.350 kg are allowed.</summary>
    public bool IsWeighted { get; set; }
    public string HsnCode { get; set; } = string.Empty;
    public bool IsActive { get; set; } = true;
}
