using SMart.POS.Hardware.Printing;

namespace SMart.POS.Hardware;

/// <summary>
/// Null implementations used when no hardware is attached, or when a peripheral
/// fails. Billing must never be blocked by a printer/cash-drawer failure.
/// </summary>
public sealed class NullLabelPrinter : ILabelPrinter
{
    public Task<bool> PrintLabelAsync(string sku, string name, decimal price, string barcode, CancellationToken ct = default) =>
        Task.FromResult(false);
}

public sealed class NullCashDrawer : ICashDrawer
{
    public Task OpenAsync(CancellationToken ct = default) => Task.CompletedTask;
}

public sealed class NullCustomerDisplay : ICustomerDisplay
{
    public Task ShowTotalAsync(decimal total, CancellationToken ct = default) => Task.CompletedTask;
    public Task ShowMessageAsync(string message, CancellationToken ct = default) => Task.CompletedTask;
}

public sealed class NullReceiptPrinter : IReceiptPrinter
{
    public bool IsOnline => false;

    public Task<bool> PrintTextAsync(string text, CancellationToken ct = default) => Task.FromResult(false);
    public Task<bool> PrintRawAsync(byte[] data, CancellationToken ct = default) => Task.FromResult(false);
    public Task<bool> OpenCashDrawerAsync(CancellationToken ct = default) => Task.FromResult(false);
}