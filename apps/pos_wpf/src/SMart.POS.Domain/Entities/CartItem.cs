using System.ComponentModel;
using System.Runtime.CompilerServices;

namespace SMart.POS.Domain.Entities;

public sealed class CartItem : INotifyPropertyChanged
{
    private decimal _quantity;

    public event PropertyChangedEventHandler? PropertyChanged;

    public CartItem(Product product, decimal quantity, decimal discountAmount = 0m)
    {
        Product = product;
        _quantity = quantity;
        DiscountAmount = discountAmount;
    }

    public Product Product { get; }

    public decimal Quantity
    {
        get => _quantity;
        set
        {
            if (_quantity == value)
            {
                return;
            }

            _quantity = value;
            NotifyComputed();
        }
    }

    public decimal DiscountAmount { get; set; }

    /// <summary>Line discount expressed as % of the gross line value.</summary>
    public decimal DiscountPercent
    {
        get => GrossSubtotal == 0m
            ? 0m
            : Math.Round(TotalDiscount / GrossSubtotal * 100m, 2);
        set
        {
            var pct = Math.Clamp(value, 0m, 100m);
            DiscountAmount = Money.Round(GrossSubtotal * pct / 100m);
            NotifyComputed();
        }
    }

    public decimal GrossSubtotal => Money.Round(Product.SellingPrice * Quantity);

    public decimal TotalDiscount => Math.Clamp(DiscountAmount, 0m, GrossSubtotal);

    public decimal NetSubtotal => Math.Max(0, GrossSubtotal - TotalDiscount);

    /// <summary>
    /// Taxable amount calculated from the price before GST (GST-inclusive model).
    /// </summary>
    public decimal TaxableAmount => Money.ExtractGst(NetSubtotal, Product.GstRate).Taxable;

    public decimal TotalGst => NetSubtotal - TaxableAmount;

    public decimal CgstAmount => Money.ExtractGst(NetSubtotal, Product.GstRate).Cgst;

    public decimal SgstAmount => Money.ExtractGst(NetSubtotal, Product.GstRate).Sgst;

    public decimal LineTotal => NetSubtotal;

    public CartItem WithQuantity(decimal quantity) => new(Product, quantity, DiscountAmount);

    public CartItem WithDiscount(decimal discount) => new(Product, Quantity, discount);

    private void NotifyComputed()
    {
        foreach (var name in new[]
                 {
                     nameof(Quantity), nameof(GrossSubtotal), nameof(TotalDiscount),
                     nameof(DiscountPercent), nameof(NetSubtotal), nameof(TaxableAmount),
                     nameof(TotalGst), nameof(CgstAmount), nameof(SgstAmount), nameof(LineTotal),
                 })
        {
            PropertyChanged?.Invoke(this, new PropertyChangedEventArgs(name));
        }
    }
}
