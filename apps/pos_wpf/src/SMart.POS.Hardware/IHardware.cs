namespace SMart.POS.Hardware;

public interface IBarcodeScanner
{
    /// <summary>
    /// Fired whenever a barcode is fully scanned (typically terminated by Enter
    /// from a USB keyboard-wedge scanner).
    /// </summary>
    event EventHandler<string>? BarcodeScanned;

    void Start();
    void Stop();
}

public interface IReceiptPrinter
{
    bool IsOnline { get; }
    Task<bool> PrintTextAsync(string text, CancellationToken ct = default);
    Task<bool> PrintRawAsync(byte[] data, CancellationToken ct = default);
    Task<bool> OpenCashDrawerAsync(CancellationToken ct = default);
}

public interface ILabelPrinter
{
    Task<bool> PrintLabelAsync(string sku, string name, decimal price, string barcode, CancellationToken ct = default);
}

public interface ICashDrawer
{
    Task OpenAsync(CancellationToken ct = default);
}

public interface ICustomerDisplay
{
    Task ShowTotalAsync(decimal total, CancellationToken ct = default);
    Task ShowMessageAsync(string message, CancellationToken ct = default);
}