namespace SMart.POS.Domain.Entities;

public sealed class PosConfig
{
    public Guid TerminalId { get; set; } = Guid.NewGuid();
    public string TerminalCode { get; set; } = "POS-01";
    public string StoreName { get; set; } = "S-Mart";
    public string StoreAddress { get; set; } = string.Empty;
    public string StorePhone { get; set; } = string.Empty;
    public string Gstin { get; set; } = string.Empty;
    public string ApiBaseUrl { get; set; } = "http://localhost:8000";
    public string ReceiptPrinterName { get; set; } = string.Empty;
    public string LabelPrinterName { get; set; } = string.Empty;
    public bool CashDrawerEnabled { get; set; } = true;
    public int NextBillNumber { get; set; } = 1;
    /// <summary>Financial year the serial belongs to; it restarts each April.</summary>
    public string BillSeries { get; set; } = string.Empty;
}
