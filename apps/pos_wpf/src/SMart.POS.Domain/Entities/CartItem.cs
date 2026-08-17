namespace SMart.POS.Domain.Entities;

public sealed class CartItem
{
    public CartItem(Product product, int quantity, decimal discountAmount = 0m)
    {
        Product = product;
        Quantity = quantity;
        DiscountAmount = discountAmount;
    }

    public Product Product { get; }
    public int Quantity { get; set; }
    public decimal DiscountAmount { get; set; }

    public decimal GrossSubtotal => Product.SellingPrice * Quantity;

    public decimal TotalDiscount => DiscountAmount;

    public decimal NetSubtotal => Math.Max(0, GrossSubtotal - TotalDiscount);

    /// <summary>
    /// Taxable amount calculated from the price before GST (GST-inclusive model).
    /// </summary>
    public decimal TaxableAmount => NetSubtotal / (1 + (Product.GstRate / 100));

    public decimal TotalGst => NetSubtotal - TaxableAmount;

    public decimal CgstAmount => TotalGst / 2;

    public decimal SgstAmount => TotalGst / 2;

    public decimal LineTotal => NetSubtotal;

    public CartItem WithQuantity(int quantity) => new(Product, quantity, DiscountAmount);

    public CartItem WithDiscount(decimal discount) => new(Product, Quantity, discount);
}