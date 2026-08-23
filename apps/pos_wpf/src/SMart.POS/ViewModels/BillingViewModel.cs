using System.Collections.ObjectModel;
using System.Windows.Input;
using SMart.POS.Application.Billing;
using SMart.POS.Application.Cart;
using SMart.POS.Application.Catalog;
using SMart.POS.Domain.Entities;
using SMart.POS.Hardware;

namespace SMart.POS.ViewModels;

public sealed class BillingViewModel : ViewModelBase
{
    private readonly ProductCatalogService _catalog;
    private readonly CartService _cart;
    private readonly BillingService _billing;
    private readonly IBarcodeScanner _scanner;

    private string _searchText = string.Empty;
    private string _customerPhone = string.Empty;
    private string _selectedPaymentMethod = "CASH";
    private decimal _receivedAmount;
    private bool _receivedDirty;
    private string _statusMessage = "Ready.";
    private bool _showReceipt;
    private string _lastBillNo = string.Empty;
    private decimal _lastGrandTotal;
    private int _lastUnits;
    private string _lastPaymentSummary = string.Empty;
<<<<<<< HEAD
=======

    public static readonly string[] PaymentMethods = { "CASH", "UPI", "CARD", "CREDIT" };

    /// <summary>A cart parked with F10, restorable via Ctrl+H.</summary>
    public sealed record HeldBill(string Label, IReadOnlyList<CartItem> Items, string Phone, string Method, DateTimeOffset SavedAt);
>>>>>>> version-2

    public BillingViewModel(
        ProductCatalogService catalog,
        CartService cart,
        BillingService billing,
        IBarcodeScanner scanner)
    {
        _catalog = catalog;
        _cart = cart;
        _billing = billing;
        _scanner = scanner;

        AddItemCommand = new RelayCommand(() => _ = AddItemAsync());
        CompleteSaleCommand = new RelayCommand(() => _ = CompleteSaleAsync());
        ClearCartCommand = new RelayCommand(ClearCart);
        CloseReceiptCommand = new RelayCommand(CloseReceipt);
<<<<<<< HEAD
=======
        NewBillCommand = new RelayCommand(NewBill);
        HoldBillCommand = new RelayCommand(HoldBill);
>>>>>>> version-2
        AddToCartCommand = new ParameterRelayCommand(p => { if (p is Product product) AddToCart(product); });
        IncrementItemCommand = new ParameterRelayCommand(p => { if (p is CartItem item) ChangeQuantity(item, item.Quantity + 1); });
        DecrementItemCommand = new ParameterRelayCommand(p => { if (p is CartItem item) ChangeQuantity(item, item.Quantity - 1); });
        RemoveItemCommand = new ParameterRelayCommand(p => { if (p is CartItem item) RemoveItem(item); });

        _scanner.BarcodeScanned += (_, barcode) => _ = HandleBarcodeAsync(barcode);
        _ = LoadSearchResultsAsync();
    }

    public IReadOnlyCollection<CartItem> Items => _cart.Items;

    public ObservableCollection<Product> SearchResults { get; } = new();

<<<<<<< HEAD
=======
    public List<HeldBill> HeldBills { get; } = new();

>>>>>>> version-2
    public string SearchText
    {
        get => _searchText;
        set
        {
            if (SetProperty(ref _searchText, value))
            {
                _ = LoadSearchResultsAsync();
            }
        }
<<<<<<< HEAD
    }

    public string CustomerName
    {
        get => _customerName;
        set => SetProperty(ref _customerName, value);
=======
>>>>>>> version-2
    }

    public string CustomerPhone
    {
        get => _customerPhone;
        set => SetProperty(ref _customerPhone, value);
    }

    public string SelectedPaymentMethod
    {
        get => _selectedPaymentMethod;
        set
        {
            if (SetProperty(ref _selectedPaymentMethod, value))
            {
                OnCartChanged();
            }
        }
    }

    /// <summary>Amount the customer handed over. Defaults to the bill total.</summary>
    public decimal ReceivedAmount
    {
        get => _receivedAmount;
        set
        {
            _receivedDirty = true;
            if (SetProperty(ref _receivedAmount, value))
            {
                OnCartChanged();
            }
        }
    }

    public IReadOnlyList<string> MethodChips => PaymentMethods;

    public string StatusMessage
    {
        get => _statusMessage;
        set => SetProperty(ref _statusMessage, value);
    }

    public bool ShowReceipt
    {
        get => _showReceipt;
        private set => SetProperty(ref _showReceipt, value);
    }

    public string LastBillNo
    {
        get => _lastBillNo;
        private set => SetProperty(ref _lastBillNo, value);
    }

    public decimal LastGrandTotal
    {
        get => _lastGrandTotal;
        private set => SetProperty(ref _lastGrandTotal, value);
    }

    public int LastUnits
    {
        get => _lastUnits;
        private set => SetProperty(ref _lastUnits, value);
    }

    public string LastPaymentSummary
    {
        get => _lastPaymentSummary;
        private set => SetProperty(ref _lastPaymentSummary, value);
    }

<<<<<<< HEAD
=======
    public int ItemCount => Items.Count;
    public decimal Subtotal => _cart.GrossSubtotal;
    public decimal GstTotal => _cart.TotalGst;
>>>>>>> version-2
    public decimal GrandTotal => _cart.GrandTotal;
    public decimal Discount => _cart.TotalDiscount;
    public int TotalUnits => _cart.TotalUnits;
<<<<<<< HEAD
=======

    /// <summary>Change to hand back, or the khata balance still owed.</summary>
    public string SettlementText
    {
        get
        {
            var received = _receivedDirty ? _receivedAmount : _cart.GrandTotal;
            var diff = received - _cart.GrandTotal;
            return diff >= 0m
                ? $"CHANGE ₹{diff:0.00}"
                : $"UDHAAR (KHATA) ₹{-diff:0.00}";
        }
    }

    public bool HasShortfall
    {
        get
        {
            var received = _receivedDirty ? _receivedAmount : _cart.GrandTotal;
            return received < _cart.GrandTotal - 0.005m;
        }
    }
>>>>>>> version-2

    public ICommand AddItemCommand { get; }
    public ICommand CompleteSaleCommand { get; }
    public ICommand ClearCartCommand { get; }
    public ICommand CloseReceiptCommand { get; }
<<<<<<< HEAD
=======
    public ICommand NewBillCommand { get; }
    public ICommand HoldBillCommand { get; }
>>>>>>> version-2
    public ICommand AddToCartCommand { get; }
    public ICommand IncrementItemCommand { get; }
    public ICommand DecrementItemCommand { get; }
    public ICommand RemoveItemCommand { get; }

    public async Task HandleBarcodeAsync(string barcode)
    {
        if (string.IsNullOrWhiteSpace(barcode))
        {
            return;
        }

        var product = await _catalog.FindByBarcodeAsync(barcode);
        if (product is null)
        {
            StatusMessage = $"Not found: {barcode}";
            return;
        }

        _cart.Add(product);
        StatusMessage = $"Added {product.Name} ({product.Sku})";
        OnCartChanged();
    }

    public async Task AddItemAsync()
    {
        var product = await _catalog.FindByBarcodeAsync(SearchText);
        if (product is null)
        {
            var results = await _catalog.SearchAsync(SearchText);
            if (results.Count == 0)
            {
                StatusMessage = $"No product for '{SearchText}'";
                return;
            }

            product = results[0];
        }

        _cart.Add(product);
        StatusMessage = $"Added {product.Name}";
        SearchText = string.Empty;
        OnCartChanged();
    }

    public void AddToCart(Product product)
    {
        _cart.Add(product);
        StatusMessage = $"Added {product.Name}";
        OnCartChanged();
    }

    public void ChangeQuantity(CartItem item, int quantity)
    {
        _cart.ChangeQuantity(item, quantity);
        OnCartChanged();
    }

    public void RemoveItem(CartItem item)
    {
        _cart.Remove(item);
        StatusMessage = $"Removed {item.Product.Name}";
        OnCartChanged();
    }

    public void ClearCart()
    {
        _cart.Clear();
        StatusMessage = "Cart cleared.";
<<<<<<< HEAD
        OnCartChanged();
    }

    public void CloseReceipt()
    {
        ShowReceipt = false;
        CustomerName = string.Empty;
        CustomerPhone = string.Empty;
        StatusMessage = "Ready.";
=======
        ResetTender();
        OnCartChanged();
    }

    /// <summary>F4 — discard everything and start a fresh bill.</summary>
    public void NewBill()
    {
        if (_cart.IsEmpty && !_receivedDirty)
        {
            FocusRequested?.Invoke();
            return;
        }

        ClearCart();
        CustomerPhone = string.Empty;
        SelectedPaymentMethod = "CASH";
        StatusMessage = "New bill started.";
        FocusRequested?.Invoke();
    }

    /// <summary>F8 — park the current cart aside and start a fresh one.</summary>
    public void HoldBill()
    {
        if (_cart.IsEmpty)
        {
            StatusMessage = "Nothing to hold.";
            return;
        }

        var snapshot = Items.Select(i => new CartItem(i.Product, i.Quantity, i.DiscountAmount)).ToList();
        HeldBills.Insert(0, new HeldBill(
            $"{DateTimeOffset.Now:HH:mm} · {snapshot.Count} items · ₹{snapshot.Sum(i => i.LineTotal):0.00}",
            snapshot, CustomerPhone, SelectedPaymentMethod, DateTimeOffset.Now));
        if (HeldBills.Count > 20)
        {
            HeldBills.RemoveAt(HeldBills.Count - 1);
        }

        ClearCart();
        CustomerPhone = string.Empty;
        StatusMessage = $"Bill held ({HeldBills.Count} parked). Ctrl+H to restore.";
    }

    public void RestoreHeld(HeldBill held)
    {
        if (!HeldBills.Remove(held))
        {
            return;
        }

        _cart.Clear();
        foreach (var item in held.Items)
        {
            _cart.Items.Add(item);
        }

        CustomerPhone = held.Phone;
        SelectedPaymentMethod = held.Method;
        StatusMessage = $"Held bill restored ({held.Label}).";
        OnCartChanged();
        FocusRequested?.Invoke();
    }

    public void DeleteHeld(HeldBill held)
    {
        HeldBills.Remove(held);
        StatusMessage = "Held bill discarded.";
    }

    public event Action? FocusRequested;

    public void CloseReceipt()
    {
        ShowReceipt = false;
        CustomerPhone = string.Empty;
        StatusMessage = "Ready.";
        FocusRequested?.Invoke();
>>>>>>> version-2
    }

    public async Task CompleteSaleAsync()
    {
        if (_cart.IsEmpty || ShowReceipt)
        {
            return;
        }

<<<<<<< HEAD
        try
        {
            var units = _cart.TotalUnits;
            var split = new PaymentSplit(Cash, Card, Upi, Credit);
=======
        // Credit sales are khata — a customer must be on record.
        if (SelectedPaymentMethod == "CREDIT" && string.IsNullOrWhiteSpace(CustomerPhone))
        {
            StatusMessage = "Credit sale needs a customer phone (khata).";
            return;
        }

        try
        {
            var units = _cart.TotalUnits;
            var total = _cart.GrandTotal;

            // Kirana flow: whatever the customer hands over goes to the chosen
            // method; any shortfall lands on the khata (udhaar).
            var paid = Math.Clamp(_receivedDirty ? ReceivedAmount : total, 0m, total);
            var khata = total - paid;
            var split = SelectedPaymentMethod switch
            {
                "UPI" => new PaymentSplit(0m, 0m, paid, khata),
                "CARD" => new PaymentSplit(0m, paid, 0m, khata),
                "CREDIT" => new PaymentSplit(0m, 0m, 0m, total),
                _ => new PaymentSplit(paid, 0m, 0m, khata),
            };
>>>>>>> version-2

            var sale = await _billing.CompleteSaleAsync(
                split,
                null,
                string.IsNullOrWhiteSpace(CustomerPhone) ? null : CustomerPhone);

            LastBillNo = sale.BillNo;
            LastGrandTotal = sale.GrandTotal;
            LastUnits = units;
            LastPaymentSummary = BuildPaymentSummary(split, sale.GrandTotal);
            ShowReceipt = true;

<<<<<<< HEAD
            StatusMessage = $"Bill {sale.BillNo} completed: ₹{sale.GrandTotal:0.00}";
            Cash = Card = Upi = Credit = 0m;
=======
            StatusMessage = "Sale completed successfully";
            _receivedAmount = 0m;
            _receivedDirty = false;
            OnPropertyChanged(nameof(ReceivedAmount));
>>>>>>> version-2
            OnCartChanged();
        }
        catch (Exception ex)
        {
            StatusMessage = $"Error: {ex.Message}";
        }
    }

    public void OnCartChanged()
    {
        // Auto-fill the tender box until the cashier types a custom amount.
        if (!_receivedDirty)
        {
            _receivedAmount = _cart.GrandTotal;
            OnPropertyChanged(nameof(ReceivedAmount));
        }

        OnPropertyChanged(nameof(ItemCount));
        OnPropertyChanged(nameof(Subtotal));
        OnPropertyChanged(nameof(GstTotal));
        OnPropertyChanged(nameof(Items));
        OnPropertyChanged(nameof(GrandTotal));
        OnPropertyChanged(nameof(Discount));
        OnPropertyChanged(nameof(TotalUnits));
<<<<<<< HEAD
=======
        OnPropertyChanged(nameof(SettlementText));
        OnPropertyChanged(nameof(HasShortfall));
>>>>>>> version-2
    }

    public async Task LoadSearchResultsAsync()
    {
        var results = await _catalog.SearchAsync(SearchText, limit: 60);
        SearchResults.Clear();
        foreach (var product in results)
        {
            SearchResults.Add(product);
        }
    }

<<<<<<< HEAD
=======
    public Task<List<Sale>> GetRecentSalesAsync() => _billing.GetRecentSalesAsync();

    /// <summary>F7 — reprint a saved bill's receipt.</summary>
    public async Task ReprintBillAsync(Sale sale)
    {
        StatusMessage = $"Reprinting {sale.BillNo}…";
        var ok = await _billing.ReprintReceiptAsync(sale);
        StatusMessage = ok
            ? $"Reprinted {sale.BillNo}."
            : $"No receipt printer configured — cannot print {sale.BillNo}.";
    }

    private void ResetTender()
    {
        _receivedDirty = false;
        _receivedAmount = 0m;
        OnPropertyChanged(nameof(ReceivedAmount));
    }

>>>>>>> version-2
    private static string BuildPaymentSummary(PaymentSplit split, decimal grandTotal)
    {
        var parts = new List<string>();

        if (split.Cash > 0m)
        {
            parts.Add($"Cash ₹{split.Cash:0.00}");
        }

        if (split.Card > 0m)
        {
            parts.Add($"Card ₹{split.Card:0.00}");
        }

        if (split.Upi > 0m)
        {
            parts.Add($"UPI ₹{split.Upi:0.00}");
        }

        if (split.Credit > 0m)
        {
<<<<<<< HEAD
            parts.Add($"Credit ₹{split.Credit:0.00}");
=======
            parts.Add($"Udhaar ₹{split.Credit:0.00}");
>>>>>>> version-2
        }

        var change = split.TotalPaid - grandTotal;
        if (change > 0.005m)
        {
            parts.Add($"Change ₹{change:0.00}");
        }

        return parts.Count == 0 ? "—" : string.Join("  •  ", parts);
    }
}
