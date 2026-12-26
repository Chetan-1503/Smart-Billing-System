namespace SMart.POS.Domain;

/// <summary>
/// GST-inclusive bill arithmetic. Shelf prices already contain GST, so tax is
/// extracted, never added. The rounding matches the server's <c>money.rs</c>
/// (both are checked against <c>shared/contracts/gst-vectors.json</c>), so a
/// bill printed offline equals the bill stored on the server.
/// </summary>
public static class Money
{
    public static decimal Round(decimal value) =>
        Math.Round(value, 2, MidpointRounding.AwayFromZero);

    public static (decimal Taxable, decimal Cgst, decimal Sgst) ExtractGst(decimal net, decimal gstRate)
    {
        var taxable = Round(net / (1 + gstRate / 100m));
        var tax = net - taxable;
        var sgst = Math.Floor(tax * 100m / 2m) / 100m;
        return (taxable, tax - sgst, sgst);
    }
}
