using System.Runtime.InteropServices;
using System.Text;

namespace SMart.POS.Hardware.Printing;

/// <summary>
/// Receipt printer that writes raw ESC/POS bytes to a Windows printer via the
/// WINSPOOL RAW data type. Works with Epson/Thermal drivers and USB/network printers.
/// </summary>
public sealed class RawReceiptPrinter : IReceiptPrinter
{
    private readonly string _printerName;

    public RawReceiptPrinter(string printerName) => _printerName = printerName;

    public bool IsOnline
    {
        get
        {
            var defaults = new PRINTER_DEFAULTS { DesiredAccess = PRINTER_ACCESS_USE };
            if (!OpenPrinter(_printerName, out var hPrinter, ref defaults))
            {
                return false;
            }

            try
            {
                var info = new PRINTER_INFO_2();
                if (GetPrinter(hPrinter, 2, IntPtr.Zero, 0, out var bytesNeeded))
                {
                    return true;
                }

                if (bytesNeeded > 0)
                {
                    var buffer = Marshal.AllocHGlobal(bytesNeeded);
                    try
                    {
                        if (GetPrinter(hPrinter, 2, buffer, bytesNeeded, out _))
                        {
                            info = Marshal.PtrToStructure<PRINTER_INFO_2>(buffer);
                            return (info.Status & (PRINTER_STATUS_OFFLINE | PRINTER_STATUS_ERROR)) == 0;
                        }
                    }
                    finally
                    {
                        Marshal.FreeHGlobal(buffer);
                    }
                }
            }
            finally
            {
                ClosePrinter(hPrinter);
            }

            return false;
        }
    }

    public async Task<bool> PrintTextAsync(string text, CancellationToken ct = default)
    {
        var bytes = Encoding.UTF8.GetBytes(text);
        return await PrintRawAsync(bytes, ct);
    }

    public async Task<bool> PrintRawAsync(byte[] data, CancellationToken ct = default)
    {
        return await Task.Run(() =>
        {
            var defaults = new PRINTER_DEFAULTS
            {
                DesiredAccess = PRINTER_ACCESS_USE,
            };

            if (!OpenPrinter(_printerName, out var hPrinter, ref defaults))
            {
                return false;
            }

            try
            {
                var printerNamePtr = Marshal.StringToCoTaskMemUni(_printerName);
                var datatypePtr = Marshal.StringToCoTaskMemUni("RAW");

                if (!StartDocPrinter(hPrinter, 1, new DOC_INFO_1
                    {
                        pDocName = "S-Mart Receipt",
                        pDatatype = "RAW",
                        pOutputFile = null,
                    }))
                {
                    Marshal.FreeCoTaskMem(printerNamePtr);
                    Marshal.FreeCoTaskMem(datatypePtr);
                    return false;
                }

                StartPagePrinter(hPrinter);

                var gcHandle = System.Runtime.InteropServices.GCHandle.Alloc(data, System.Runtime.InteropServices.GCHandleType.Pinned);
                try
                {
                    var ptr = gcHandle.AddrOfPinnedObject();
                    var written = 0;
                    WritePrinter(hPrinter, ptr, data.Length, out written);
                }
                finally
                {
                    gcHandle.Free();
                }

                EndPagePrinter(hPrinter);
                EndDocPrinter(hPrinter);

                Marshal.FreeCoTaskMem(printerNamePtr);
                Marshal.FreeCoTaskMem(datatypePtr);
                return true;
            }
            finally
            {
                ClosePrinter(hPrinter);
            }
        }, ct);
    }

    public async Task<bool> OpenCashDrawerAsync(CancellationToken ct = default)
    {
        // Standard ESC/POS cash drawer kick (pin 2)
        byte[] kick = { 0x1B, 0x70, 0x00, 0x19, 0xFA };
        return await PrintRawAsync(kick, ct);
    }

    // ---- WINSPOOL interop ----
    private const int PRINTER_ACCESS_USE = 0x08;
    private const int PRINTER_STATUS_OFFLINE = 0x10;
    private const int PRINTER_STATUS_ERROR = 0x02;

    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
    private struct PRINTER_DEFAULTS
    {
        public IntPtr pDatatype;
        public IntPtr pDevMode;
        public int DesiredAccess;
    }

    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
    private struct PRINTER_INFO_2
    {
        public string? pServerName;
        public string? pPrinterName;
        public string? pShareName;
        public string? pPortName;
        public string? pDriverName;
        public string? pComment;
        public string? pLocation;
        public IntPtr pDevMode;
        public string? pSepFile;
        public string? pPrintProcessor;
        public string? pDatatype;
        public string? pParameters;
        public IntPtr pSecurityDescriptor;
        public int Attributes;
        public int Priority;
        public int DefaultPriority;
        public int StartTime;
        public int UntilTime;
        public int Status;
        public int cJobs;
        public int AveragePPM;
    }

    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
    private struct DOC_INFO_1
    {
        public string? pDocName;
        public string? pDatatype;
        public string? pOutputFile;
    }

    [DllImport("winspool.drv", CharSet = CharSet.Unicode, SetLastError = true)]
    private static extern bool OpenPrinter(string printerName, out IntPtr hPrinter, ref PRINTER_DEFAULTS defaults);

    [DllImport("winspool.drv", SetLastError = true)]
    private static extern bool ClosePrinter(IntPtr hPrinter);

    [DllImport("winspool.drv", CharSet = CharSet.Unicode, SetLastError = true)]
    private static extern bool GetPrinter(IntPtr hPrinter, int level, IntPtr buffer, int bufferSize, out int bytesNeeded);

    [DllImport("winspool.drv", CharSet = CharSet.Unicode, SetLastError = true)]
    private static extern bool StartDocPrinter(IntPtr hPrinter, int level, [In] DOC_INFO_1 docInfo);

    [DllImport("winspool.drv", SetLastError = true)]
    private static extern bool EndDocPrinter(IntPtr hPrinter);

    [DllImport("winspool.drv", SetLastError = true)]
    private static extern bool StartPagePrinter(IntPtr hPrinter);

    [DllImport("winspool.drv", SetLastError = true)]
    private static extern bool EndPagePrinter(IntPtr hPrinter);

    [DllImport("winspool.drv", SetLastError = true)]
    private static extern bool WritePrinter(IntPtr hPrinter, IntPtr buffer, int bufferSize, out int written);
}