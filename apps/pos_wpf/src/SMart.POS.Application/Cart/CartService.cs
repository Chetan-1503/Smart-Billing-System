using System.Collections.ObjectModel;
using SMart.POS.Domain.Entities;

namespace SMart.POS.Application.Cart;

public sealed class CartService
{
    public ObservableCollection<CartItem> Items { get; } = new();

    public void Add(Product product, decimal quantity = 1m)
    {
        if (quantity <= 0)
        {
            return;
        }

        var existing = Items.FirstOrDefault(i => i.Product.Sku == product.Sku);
        if (existing is not null)
        {
            existing.Quantity += quantity;
            return;
        }

        Items.Add(new CartItem(product, quantity));
    }

    public void ChangeQuantity(CartItem item, decimal quantity)
    {
        if (quantity <= 0)
        {
            Items.Remove(item);
            return;
        }

        item.Quantity = quantity;
    }

    public void Remove(CartItem item) => Items.Remove(item);

    public void Clear() => Items.Clear();

    public bool IsEmpty => Items.Count == 0;

    /// <summary>Pieces in the cart; a weighed item counts as one.</summary>
    public int TotalUnits => Items.Sum(i => i.Product.IsWeighted ? 1 : (int)i.Quantity);

    public decimal GrossSubtotal => Items.Sum(i => i.GrossSubtotal);

    public decimal TotalDiscount => Items.Sum(i => i.TotalDiscount);

    public decimal NetSubtotal => Math.Max(0, GrossSubtotal - TotalDiscount);

    public decimal TaxableAmount => Items.Sum(i => i.TaxableAmount);

    public decimal TotalGst => Items.Sum(i => i.TotalGst);

    public decimal CgstAmount => Items.Sum(i => i.CgstAmount);

    public decimal SgstAmount => Items.Sum(i => i.SgstAmount);

    public decimal GrandTotal => NetSubtotal;
}
