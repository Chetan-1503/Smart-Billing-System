using System.ComponentModel;
using System.Runtime.CompilerServices;

namespace SMart.POS.Domain.Entities;

public sealed class CartItem : INotifyPropertyChanged
{
    private int _quantity;

    public event PropertyChangedEventHandler? PropertyChanged;

    public CartItem(Product product, int quantity, decimal discountAmount = 0m)
    {
        Product = product;
        _quantity = quantity;
        DiscountAmount = discountAmount;
    }

    public Product Product { get; }

    public int Quantity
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
            DiscountAmount = Math.Round(GrossSubtotal * pct / 100m, 2);
            NotifyComputed();
        }
    }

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

    private void NotifyComputed()
    {
        foreach (var name in new[]
                 {
                     nameof(Quantity), nameof(GrossSubtotal), nameof(TotalDiscount),
<<<<<<< HEAD
                     nameof(NetSubtotal), nameof(TaxableAmount), nameof(TotalGst),
                     nameof(CgstAmount), nameof(SgstAmount), nameof(LineTotal),
=======
                     nameof(DiscountPercent), nameof(NetSubtotal), nameof(TaxableAmount),
                     nameof(TotalGst), nameof(CgstAmount), nameof(SgstAmount), nameof(LineTotal),
>>>>>>> version-2
                 })
        {
            PropertyChanged?.Invoke(this, new PropertyChangedEventArgs(name));
        }
    }
}
