using System.Text.Json;
using SMart.POS.Domain;
using SMart.POS.Domain.Entities;
using Xunit;

namespace SMart.POS.Tests;

public class MoneyTests
{
    /// <summary>The server runs the same file (money.rs), so both ends agree to the paisa.</summary>
    [Fact]
    public void Cart_lines_match_the_contract_shared_with_the_server()
    {
        var file = Path.Combine(AppContext.BaseDirectory, "gst-vectors.json");
        using var doc = JsonDocument.Parse(File.ReadAllText(file));
        foreach (var v in doc.RootElement.EnumerateArray())
        {
            decimal N(string key) => v.GetProperty(key).GetDecimal();
            var product = new Product { SellingPrice = N("unit_price"), GstRate = N("gst_rate") };
            var line = new CartItem(product, N("quantity"), N("discount"));

            Assert.Equal(N("net"), line.LineTotal);
            Assert.Equal(N("taxable"), line.TaxableAmount);
            Assert.Equal(N("cgst"), line.CgstAmount);
            Assert.Equal(N("sgst"), line.SgstAmount);
        }
    }

    [Fact]
    public void Bill_numbers_follow_the_gst_rules()
    {
        var march = new DateTimeOffset(2027, 3, 31, 12, 0, 0, TimeSpan.Zero);
        Assert.Equal("P01/2627/000123", BillNumber.Format("POS-01", march, 123));
        Assert.Equal("P01/2728/000001", BillNumber.Format("POS-01", march.AddDays(1), 1));
        Assert.Equal("P02/2627/000123", BillNumber.Format("POS-02", march, 123));
        Assert.True(BillNumber.Format("POS-12", march, 999_999).Length <= BillNumber.MaxLength);
    }
}
