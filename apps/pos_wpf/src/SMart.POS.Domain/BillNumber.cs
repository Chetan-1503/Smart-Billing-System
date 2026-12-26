namespace SMart.POS.Domain;

/// <summary>
/// Bill numbers such as <c>P01/2627/000123</c>: counter, Indian financial year
/// (April to March) and a running serial. GST allows at most 16 characters and
/// a series must be unique within a financial year.
/// </summary>
public static class BillNumber
{
    public const int MaxLength = 16;

    public static string FinancialYear(DateTimeOffset date)
    {
        var start = date.Month >= 4 ? date.Year : date.Year - 1;
        return $"{start % 100:00}{(start + 1) % 100:00}";
    }

    public static string Format(string terminalCode, DateTimeOffset date, int serial)
    {
        // "POS-01" → "P01": keep the digits, they are what tells counters apart.
        var digits = new string(terminalCode.Where(char.IsAsciiDigit).ToArray());
        var counter = digits.Length > 0
            ? "P" + digits[^Math.Min(2, digits.Length)..].PadLeft(2, '0')
            : new string(terminalCode.Where(char.IsAsciiLetterOrDigit).Take(3).ToArray()).ToUpperInvariant();
        return $"{counter}/{FinancialYear(date)}/{serial:000000}";
    }
}
