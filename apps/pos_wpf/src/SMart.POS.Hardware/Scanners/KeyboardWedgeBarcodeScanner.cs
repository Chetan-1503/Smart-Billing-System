using System.Text;

namespace SMart.POS.Hardware.Scanners;

/// <summary>
/// Keyboard-wedge barcode scanner. USB scanners present themselves as keyboards
/// and emit the barcode followed by an Enter keystroke. This class is UI-agnostic:
/// the host window feeds typed characters in, and it detects a completed scan by
/// buffering rapid keystrokes and flushing on Enter.
/// </summary>
public sealed class KeyboardWedgeBarcodeScanner : IBarcodeScanner
{
    private readonly object _lock = new();
    private readonly StringBuilder _buffer = new();
    private bool _enabled;
    private DateTimeOffset _lastFeedAt;

    public event EventHandler<string>? BarcodeScanned;

    public void Start()
    {
        _enabled = true;
    }

    public void Stop()
    {
        _enabled = false;
        lock (_lock)
        {
            _buffer.Clear();
        }
    }

    /// <summary>
    /// Feed a single character. Returns true if this key press was consumed as
    /// part of a barcode read (so the caller knows not to treat it as input).
    /// </summary>
    public bool Feed(char ch)
    {
        if (!_enabled)
        {
            return false;
        }

        lock (_lock)
        {
            var now = DateTimeOffset.UtcNow;
            // Scanner bursts come within ~50ms of each other; a big gap means a
            // human typed it, so reset the buffer.
            if (_buffer.Length > 0 && (now - _lastFeedAt).TotalMilliseconds > 50)
            {
                _buffer.Clear();
            }

            _lastFeedAt = now;
            _buffer.Append(ch);
            return true;
        }
    }

    /// <summary>
    /// Feed a backspace (scanner rarely sends one, but humans might).
    /// </summary>
    public bool FeedBackspace()
    {
        if (!_enabled)
        {
            return false;
        }

        lock (_lock)
        {
            if (_buffer.Length > 0)
            {
                _buffer.Length -= 1;
            }

            return true;
        }
    }

    /// <summary>
    /// Feed the Enter keystroke. Returns true if a complete barcode was
    /// delivered, firing <see cref="BarcodeScanned"/>.
    /// </summary>
    public bool FeedEnter()
    {
        if (!_enabled)
        {
            return false;
        }

        lock (_lock)
        {
            var barcode = _buffer.ToString();
            _buffer.Clear();
            if (barcode.Length > 0)
            {
                BarcodeScanned?.Invoke(this, barcode);
                return true;
            }

            return false;
        }
    }
}