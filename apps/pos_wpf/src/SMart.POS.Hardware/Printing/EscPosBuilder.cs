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
        buffer.AppendLine(Line());
        buffer.AppendLine(Row($"Bill: {sale.BillNo}", sale.CreatedAt.ToString("dd-MM-yyyy HH:mm")));
        if (sale.CustomerPhone is not null)
        {
            buffer.AppendLine(Row("Customer:", sale.CustomerPhone));
        }
        buffer.AppendLine(Line());
        buffer.AppendLine(Row("ITEM", "QTY x RATE    TOTAL"));
        buffer.AppendLine(Line());

        int totalUnits = 0;

        foreach (var item in items)
        {
            totalUnits += item.Quantity;

            var nameLine = item.ProductName.Length > 22 ? item.ProductName[..22] : item.ProductName;
            var priceLine = $"{item.Quantity} x {item.UnitPrice:0.00}";
            var totalLine = $"₹{item.LineTotal:0.00}";
            buffer.AppendLine(Row(nameLine, $"{priceLine} {totalLine}"));
        }

        buffer.AppendLine(Line());
        buffer.AppendLine(Row($"Items: {totalUnits}", ""));
        buffer.AppendLine(Row("GRAND TOTAL:", $"₹{sale.GrandTotal:0.00}"));
        buffer.AppendLine(Line());

        if (sale.PaymentSplit.Cash > 0) buffer.AppendLine(Row("Cash:", $"₹{sale.PaymentSplit.Cash:0.00}"));
        if (sale.PaymentSplit.Card > 0) buffer.AppendLine(Row("Card:", $"₹{sale.PaymentSplit.Card:0.00}"));
        if (sale.PaymentSplit.Upi > 0) buffer.AppendLine(Row("UPI:", $"₹{sale.PaymentSplit.Upi:0.00}"));

        var paidTotal = sale.PaymentSplit.Cash + sale.PaymentSplit.Card + sale.PaymentSplit.Upi;
        var change = paidTotal - sale.GrandTotal;
        if (change > 0.005m)
        {
            buffer.AppendLine(Row("Change:", $"₹{change:0.00}"));
        }

        if (sale.PaymentSplit.Credit > 0.005m)
        {
            buffer.AppendLine(Row("UDHAAR (Khata):", $"₹{sale.PaymentSplit.Credit:0.00}"));
        }

        buffer.AppendLine(Line());
        buffer.AppendLine(Center("Dhanyavaad! Phir aayiye :)"));
        buffer.AppendLine(Center("Goods once sold — return in 7 days."));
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
        // ESC t 0 -> Character code table (PC437)
        bytes.AddRange(new byte[] { 0x1B, 0x74, 0x00 });

        bytes.AddRange(Encoding.UTF8.GetBytes(formattedText));

        // ESC p 0 25 250 -> Open cash drawer
        bytes.AddRange(new byte[] { 0x1B, 0x70, 0x00, 0x19, 0xFA });

        // GS V 66 0 -> Full paper cut
        bytes.AddRange(new byte[] { 0x1D, 0x56, 0x42, 0x00 });

        return bytes.ToArray();
    }
}