using System.Text;
using SMart.POS.Domain.Entities;

namespace SMart.POS.Hardware.Printing;

/// <summary>
/// Generates thermal receipt text (80mm / 48-column format) and raw ESC/POS bytes.
/// Ported from the archived Flutter POS ESC/POS builder.
/// </summary>
public static class EscPosBuilder
{
    private const int Width = 44;

    public static string BuildReceiptText(
        Sale sale,
        PosConfig config,
        IReadOnlyList<SaleItem> items)
    {
        var buffer = new StringBuilder();
        string Center(string text)
        {
            if (text.Length >= Width) return text[..Width];
            var leftPad = (Width - text.Length) / 2;
            return new string(' ', leftPad) + text;
        }

        string Line() => new('-', Width);

        string Row(string left, string right)
        {
            var available = Width - right.Length;
            if (left.Length > available)
            {
                return left[..(available - 1)] + " " + right;
            }

            return left + new string(' ', Width - left.Length - right.Length) + right;
        }

        buffer.AppendLine(Center(config.StoreName.ToUpperInvariant()));
        buffer.AppendLine(Center(config.StoreAddress));
        buffer.AppendLine(Center($"Ph: {config.StorePhone}"));
        if (!string.IsNullOrWhiteSpace(config.Gstin))
        {
            buffer.AppendLine(Center($"GSTIN: {config.Gstin}"));
            buffer.AppendLine(Center("TAX INVOICE"));
        }
        buffer.AppendLine(Line());
        buffer.AppendLine(Row($"Bill: {sale.BillNo}", sale.CreatedAt.ToString("dd-MM-yyyy HH:mm")));
        if (sale.CustomerPhone is not null)
        {
            buffer.AppendLine(Row("Customer:", sale.CustomerPhone));
        }
        buffer.AppendLine(Line());
        buffer.AppendLine(Row("ITEM", "QTY x RATE    TOTAL"));
        buffer.AppendLine(Line());

        var totalUnits = 0;

        foreach (var item in items)
        {
            totalUnits += item.Quantity == Math.Floor(item.Quantity) ? (int)item.Quantity : 1;

            var nameLine = item.ProductName.Length > 22 ? item.ProductName[..22] : item.ProductName;
            var priceLine = $"{item.Quantity:0.###} x {item.UnitPrice:0.00}";
            var totalLine = $"Rs {item.LineTotal:0.00}";
            buffer.AppendLine(Row(nameLine, $"{priceLine} {totalLine}"));
        }

        buffer.AppendLine(Line());
        buffer.AppendLine(Row($"Items: {totalUnits}", ""));
        if (sale.DiscountAmount > 0)
        {
            buffer.AppendLine(Row("Discount:", $"-Rs {sale.DiscountAmount:0.00}"));
        }
        buffer.AppendLine(Row("GRAND TOTAL:", $"Rs {sale.GrandTotal:0.00}"));
        buffer.AppendLine(Line());

        // GST is inside the prices above; customers and auditors need the split.
        buffer.AppendLine(Row("GST%   TAXABLE", "CGST      SGST"));
        foreach (var slab in items.GroupBy(i => i.GstRate).OrderBy(g => g.Key))
        {
            var taxable = slab.Sum(i => i.TaxableAmount);
            buffer.AppendLine(Row(
                $"{slab.Key,4:0.##}  {taxable,8:0.00}",
                $"{slab.Sum(i => i.CgstAmount),8:0.00}  {slab.Sum(i => i.SgstAmount),8:0.00}"));
        }
        buffer.AppendLine(Line());

        if (sale.PaymentSplit.Cash > 0) buffer.AppendLine(Row("Cash:", $"Rs {sale.PaymentSplit.Cash:0.00}"));
        if (sale.PaymentSplit.Card > 0) buffer.AppendLine(Row("Card:", $"Rs {sale.PaymentSplit.Card:0.00}"));
        if (sale.PaymentSplit.Upi > 0) buffer.AppendLine(Row("UPI:", $"Rs {sale.PaymentSplit.Upi:0.00}"));

        var paidTotal = sale.PaymentSplit.Cash + sale.PaymentSplit.Card + sale.PaymentSplit.Upi;
        var change = paidTotal - sale.GrandTotal;
        if (change > 0.005m)
        {
            buffer.AppendLine(Row("Change:", $"Rs {change:0.00}"));
        }

        if (sale.PaymentSplit.Credit > 0.005m)
        {
            buffer.AppendLine(Row("UDHAAR (Khata):", $"Rs {sale.PaymentSplit.Credit:0.00}"));
        }

        buffer.AppendLine(Line());
        buffer.AppendLine(Center("Dhanyavaad! Phir aayiye :)"));
        buffer.AppendLine(Center("Goods once sold - return in 7 days."));
        buffer.AppendLine();
        buffer.AppendLine();
        buffer.AppendLine();

        return buffer.ToString();
    }

    public static byte[] BuildReceiptBytes(string formattedText)
    {
        var bytes = new List<byte>();

        // ESC @ -> Initialize printer
        bytes.AddRange(new byte[] { 0x1B, 0x40 });
        // ESC t 0 -> Character code table (PC437). Thermal printers have no rupee
        // sign in it, which is why the text says "Rs".
        bytes.AddRange(new byte[] { 0x1B, 0x74, 0x00 });

        bytes.AddRange(Encoding.ASCII.GetBytes(formattedText));

        // ESC p 0 25 250 -> Open cash drawer
        bytes.AddRange(new byte[] { 0x1B, 0x70, 0x00, 0x19, 0xFA });

        // GS V 66 0 -> Full paper cut
        bytes.AddRange(new byte[] { 0x1D, 0x56, 0x42, 0x00 });

        return bytes.ToArray();
    }
}
