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
}