namespace SMart.POS.Domain.Entities;

public sealed class PaymentSplit
{
    public PaymentSplit() { }

    public PaymentSplit(decimal cash = 0m, decimal card = 0m, decimal upi = 0m, decimal credit = 0m)
    {
        Cash = cash;
        Card = card;
        Upi = upi;
        Credit = credit;
    }

    public decimal Cash { get; set; }
    public decimal Card { get; set; }
    public decimal Upi { get; set; }
    public decimal Credit { get; set; }

    public decimal TotalPaid => Cash + Card + Upi + Credit;

    public Dictionary<string, object> ToJson() => new()
    {
        ["cash"] = Cash,
        ["card"] = Card,
        ["upi"] = Upi,
        ["credit"] = Credit,
        ["total_paid"] = TotalPaid,
    };

    public static PaymentSplit FromJson(JsonObjectLike json) => new(
        json.GetDecimal("cash"),
        json.GetDecimal("card"),
        json.GetDecimal("upi"),
        json.GetDecimal("credit")
    );
}

/// <summary>
/// Minimal JSON accessor so the Domain layer stays dependency-free
/// (avoids pulling System.Text.Json into shared contracts).
/// </summary>
public sealed class JsonObjectLike
{
    private readonly Dictionary<string, object?> _values;

    public JsonObjectLike(Dictionary<string, object?> values) => _values = values;

    public decimal GetDecimal(string key)
    {
        if (_values.TryGetValue(key, out var value) && value is decimal d)
        {
            return d;
        }

        if (_values.TryGetValue(key, out var raw) && decimal.TryParse(raw?.ToString(), out var parsed))
        {
            return parsed;
        }

        return 0m;
    }
}