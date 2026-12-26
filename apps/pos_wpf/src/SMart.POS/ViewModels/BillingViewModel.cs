using System.Collections.ObjectModel;
using System.Windows.Input;
using SMart.POS.Application;
using SMart.POS.Application.Billing;
using SMart.POS.Application.Cart;
using SMart.POS.Application.Catalog;
using SMart.POS.Application.Returns;
using SMart.POS.Domain.Entities;
using SMart.POS.Hardware;
using SMart.POS.LocalDatabase.Repositories;

namespace SMart.POS.ViewModels;

public sealed class BillingViewModel : ViewModelBase
{
    private readonly ProductCatalogService _catalog;
    private readonly CartService _cart;
    private readonly BillingService _billing;
    private readonly ReturnService _returns;
    private readonly IBarcodeScanner _scanner;
    private readonly IHeldBillRepository _heldBills;
    private readonly ICurrentUser _user;

    private string _searchText = string.Empty;
    private string _customerPhone = string.Empty;
    private string _selectedPaymentMethod = "CASH";
    private decimal _receivedAmount;
    private bool _receivedDirty;
    private decimal _onlineAmount;
    private bool _onlineDirty;
    private string _statusMessage = "Ready.";
    private bool _showReceipt;
    private string _lastBillNo = string.Empty;
    private decimal _lastGrandTotal;
    private int _lastUnits;
    private string _lastPaymentSummary = string.Empty;
    private bool _isReturnMode;
    private Product? _returnProduct;
    private int _returnQuantity = 1;
    private string _returnReason = string.Empty;
    private Sale? _lastCompletedSale;

    public static readonly string[] PaymentMethods = { "CASH", "UPI", "CARD" };

    /// <summary>A cart parked with F10, restorable via Ctrl+H.</summary>
    public sealed record HeldBill(Guid Id, string Label, IReadOnlyList<CartItem> Items, string Phone, string Method, DateTimeOffset SavedAt);

    public BillingViewModel(
        ProductCatalogService catalog,
        CartService cart,
        BillingService billing,
        ReturnService returns,
        IBarcodeScanner scanner,
        IHeldBillRepository heldBills,
        ICurrentUser user)
    {
        _heldBills = heldBills;
        _user = user;
        _catalog = catalog;
        _cart = cart;
        _billing = billing;
        _returns = returns;
        _scanner = scanner;

        AddItemCommand = new RelayCommand(() => _ = AddItemAsync());
        CompleteSaleCommand = new RelayCommand(() => _ = CompleteSaleAsync());
        ClearCartCommand = new RelayCommand(ClearCart);
        CloseReceiptCommand = new RelayCommand(CloseReceipt);
        NewBillCommand = new RelayCommand(NewBill);
        HoldBillCommand = new RelayCommand(HoldBill);
        FullCashCommand = new RelayCommand(FillExactCash);
        FullOnlineCommand = new RelayCommand(FillExactOnline);
        AddToCartCommand = new ParameterRelayCommand(p => { if (p is Product product) AddToCart(product); });
        IncrementItemCommand = new ParameterRelayCommand(p => { if (p is CartItem item) ChangeQuantity(item, item.Quantity + 1); });
        DecrementItemCommand = new ParameterRelayCommand(p => { if (p is CartItem item) ChangeQuantity(item, item.Quantity - 1); });
        RemoveItemCommand = new ParameterRelayCommand(p => { if (p is CartItem item) RemoveItem(item); });
        ToggleReturnModeCommand = new RelayCommand(ToggleReturnMode);
        ProcessReturnCommand = new RelayCommand(() => _ = ProcessReturnAsync());
        CancelReturnCommand = new RelayCommand(CancelReturn);
        SelectReturnProductCommand = new ParameterRelayCommand(p => { if (p is Product product) SelectReturnProduct(product); });

        _scanner.BarcodeScanned += (_, barcode) => _ = HandleBarcodeAsync(barcode);
        _ = LoadSearchResultsAsync();
        _ = LoadHeldBillsAsync();
    }

    public IReadOnlyCollection<CartItem> Items => _cart.Items;

    public ObservableCollection<Product> SearchResults { get; } = new();

    public List<HeldBill> HeldBills { get; } = new();

    public bool IsReturnMode
    {
        get => _isReturnMode;
        private set => SetProperty(ref _isReturnMode, value);
    }

    public Product? ReturnProduct
    {
        get => _returnProduct;
        private set
        {
            if (SetProperty(ref _returnProduct, value))
            {
                OnPropertyChanged(nameof(ReturnStockText));
            }
        }
    }

    public int ReturnQuantity
    {
        get => _returnQuantity;
        set
        {
            var next = Math.Max(1, value);
            if (SetProperty(ref _returnQuantity, next))
            {
                OnPropertyChanged(nameof(ReturnStockText));
            }
        }
    }

    public string ReturnReason
    {
        get => _returnReason;
        set => SetProperty(ref _returnReason, value);
    }

    public string ReturnStockText => ReturnProduct is null
        ? "Select a product to return"
        : $"Current stock: {ReturnProduct.StockQuantity} · After return: {ReturnProduct.StockQuantity + ReturnQuantity}";

    public string ModeTitle => IsReturnMode ? "ITEM RETURN" : "BILL SUMMARY";
    public string PrimaryActionText => IsReturnMode
        ? $"RETURN PAKKA   ₹{GrandTotal:0.00}"
        : $"SALE PAKKA   ₹{GrandTotal:0.00}";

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

    /// <summary>Cash handed over. Defaults to the bill total until typed.</summary>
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

    /// <summary>UPI / Card ("online") amount. Must be entered before printing.</summary>
    public decimal OnlineAmount
    {
        get => _onlineAmount;
        set
        {
            _onlineDirty = true;
            if (SetProperty(ref _onlineAmount, value))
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

    public int ItemCount => Items.Count;
    public decimal Subtotal => _cart.GrossSubtotal;
    public decimal GstTotal => _cart.TotalGst;
    public decimal GrandTotal => _cart.GrandTotal;
    public decimal Discount => _cart.TotalDiscount;
    public int TotalUnits => _cart.TotalUnits;

    /// <summary>Tendered amount for the ACTIVE payment method (0 until the cashier types).</summary>
    private decimal Tendered => SelectedPaymentMethod switch
    {
        "CASH" => _receivedDirty ? _receivedAmount : 0m,
        "UPI" or "CARD" => _onlineDirty ? _onlineAmount : 0m,
        _ => 0m,
    };

    /// <summary>Change to hand back, or the amount still owed by the customer.</summary>
    public string RemainingText
    {
        get
        {
            var diff = Tendered - GrandTotal;
            return diff >= 0m
                ? $"CHANGE ₹{diff:0.00}"
                : $"REMAINING ₹{-diff:0.00}";
        }
    }

    public bool HasShortfall => Tendered < GrandTotal - 0.005m;

    public ICommand AddItemCommand { get; }
    public ICommand CompleteSaleCommand { get; }
    public ICommand ClearCartCommand { get; }
    public ICommand CloseReceiptCommand { get; }
    public ICommand NewBillCommand { get; }
    public ICommand HoldBillCommand { get; }
    public ICommand FullCashCommand { get; }
    public ICommand FullOnlineCommand { get; }
    public ICommand AddToCartCommand { get; }
    public ICommand IncrementItemCommand { get; }
    public ICommand DecrementItemCommand { get; }
    public ICommand RemoveItemCommand { get; }
    public ICommand ToggleReturnModeCommand { get; }
    public ICommand ProcessReturnCommand { get; }
    public ICommand CancelReturnCommand { get; }
    public ICommand SelectReturnProductCommand { get; }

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
        StatusMessage = IsReturnMode
            ? $"Return item added: {product.Name} ({product.Sku})"
            : $"Added {product.Name} ({product.Sku})";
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
        StatusMessage = IsReturnMode ? $"Return item added: {product.Name}" : $"Added {product.Name}";
        SearchText = string.Empty;
        OnCartChanged();
    }

    public void AddToCart(Product product)
    {
        _cart.Add(product);
        StatusMessage = IsReturnMode ? $"Return item added: {product.Name}" : $"Added {product.Name}";
        OnCartChanged();
    }

    public void ToggleReturnMode()
    {
        if (IsReturnMode)
        {
            CancelReturn();
            return;
        }

        if (!_cart.IsEmpty)
        {
            StatusMessage = "Finish or clear the current bill before starting a return.";
            return;
        }

        IsReturnMode = true;
        SearchText = string.Empty;
        ReturnProduct = null;
        ReturnQuantity = 1;
        ReturnReason = string.Empty;
        StatusMessage = "Return mode: scan or search the item to add it back to stock.";
        OnPropertyChanged(nameof(ModeTitle));
        OnPropertyChanged(nameof(PrimaryActionText));
        FocusRequested?.Invoke();
    }

    public void SelectReturnProduct(Product product)
    {
        ReturnProduct = product;
        ReturnQuantity = 1;
        SearchText = string.Empty;
        StatusMessage = $"Return selected: {product.Name}. Set quantity and confirm.";
    }

    public async Task ProcessReturnAsync()
    {
        if (!IsReturnMode || _cart.IsEmpty)
        {
            StatusMessage = "Add at least one returned product first.";
            return;
        }

        try
        {
            var refund = _cart.GrandTotal;
            var units = _cart.TotalUnits;
            var returned = _cart.Items.Select(item => (item.Product, item.Quantity, item.LineTotal)).ToList();
            foreach (var (product, quantity, amount) in returned)
            {
                var newStock = await _returns.ProcessDirectReturnAsync(product, quantity, _user.UserId, amount);
                product.StockQuantity = newStock;
            }

            _cart.Clear();
            IsReturnMode = false;
            SearchText = string.Empty;
            StatusMessage = $"Return completed: {units} item(s) back in stock. Refund ₹{refund:0.00} in cash.";
            OnCartChanged();
            OnPropertyChanged(nameof(ModeTitle));
            OnPropertyChanged(nameof(PrimaryActionText));
            FocusRequested?.Invoke();
        }
        catch (Exception ex)
        {
            StatusMessage = $"Return failed: {ex.Message}";
        }
    }

    public void ToggleOnlineMethod()
    {
        SelectedPaymentMethod = SelectedPaymentMethod == "UPI" ? "CARD" : "UPI";
        StatusMessage = $"Online method: {SelectedPaymentMethod}. Enter amount.";
    }

    public void CancelReturn()
    {
        _cart.Clear();
        IsReturnMode = false;
        ReturnProduct = null;
        ReturnQuantity = 1;
        ReturnReason = string.Empty;
        SearchText = string.Empty;
        StatusMessage = "Sale mode ready.";
        OnCartChanged();
        OnPropertyChanged(nameof(ModeTitle));
        OnPropertyChanged(nameof(PrimaryActionText));
        FocusRequested?.Invoke();
    }

    public void ChangeQuantity(CartItem item, decimal quantity)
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
        ResetTender();
        OnCartChanged();
    }

    /// <summary>F4 — discard everything and start a fresh bill.</summary>
    public void NewBill()
    {
        if (_cart.IsEmpty && !_receivedDirty && !_onlineDirty)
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
        var held = new HeldBill(
            Guid.NewGuid(),
            $"{DateTimeOffset.Now:HH:mm} · {snapshot.Count} items · ₹{snapshot.Sum(i => i.LineTotal):0.00}",
            snapshot, CustomerPhone, SelectedPaymentMethod, DateTimeOffset.Now);
        HeldBills.Insert(0, held);
        _ = _heldBills.SaveAsync(new HeldBillRecord(
            held.Id,
            held.Label,
            new HeldCart(held.Phone, held.Method,
                snapshot.Select(i => new HeldLine(i.Product.Sku, i.Quantity, i.DiscountAmount)).ToList()),
            held.SavedAt));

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

        _ = _heldBills.DeleteAsync(held.Id);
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
        _ = _heldBills.DeleteAsync(held.Id);
        StatusMessage = "Held bill discarded.";
    }

    /// <summary>Bring back bills parked before the app was closed, at today's prices.</summary>
    private async Task LoadHeldBillsAsync()
    {
        foreach (var record in await _heldBills.GetAllAsync())
        {
            var items = new List<CartItem>();
            foreach (var line in record.Cart.Lines)
            {
                if (await _catalog.FindByBarcodeAsync(line.Sku) is { } product)
                {
                    items.Add(new CartItem(product, line.Quantity, line.Discount));
                }
            }

            if (items.Count > 0)
            {
                HeldBills.Add(new HeldBill(record.Id, record.Label, items, record.Cart.Phone, record.Cart.Method, record.CreatedAt));
            }
        }
    }

    public event Action? FocusRequested;

    public void CloseReceipt()
    {
        ShowReceipt = false;
        CustomerPhone = string.Empty;
        StatusMessage = "Ready.";
        ResetTender();
        FocusRequested?.Invoke();
    }

    /// <summary>"FULL" button — accept the exact bill total as tendered.</summary>
    public void FillExactCash()
    {
        ReceivedAmount = GrandTotal;
        StatusMessage = "Exact cash taken.";
    }

    public void FillExactOnline()
    {
        OnlineAmount = GrandTotal;
        StatusMessage = "Full amount on UPI/Card.";
    }

    public async Task<bool> CompleteSaleAsync()
    {
        if (_cart.IsEmpty || ShowReceipt)
        {
            return false;
        }

        // A bill may not be printed unless an amount was actually entered
        // into the active payment box (auto-suggestion alone does not count).
        if (!ValidatePaymentEntered(out var validationMessage))
        {
            StatusMessage = validationMessage;
            return false;
        }

        try
        {
            var units = _cart.TotalUnits;
            var total = _cart.GrandTotal;
            var tendered = Tendered;

            // No khata: the bill is paid in full, by the chosen method only.
            var paid = Math.Clamp(tendered, 0m, total);
            var split = SelectedPaymentMethod switch
            {
                "UPI" => new PaymentSplit(0m, 0m, paid, 0m),
                "CARD" => new PaymentSplit(0m, paid, 0m, 0m),
                _ => new PaymentSplit(paid, 0m, 0m, 0m),
            };

            var sale = await _billing.CompleteSaleAsync(
                split,
                _user.UserId,
                null,
                string.IsNullOrWhiteSpace(CustomerPhone) ? null : CustomerPhone,
                printReceipt: false);
            _lastCompletedSale = sale;

            LastBillNo = sale.BillNo;
            LastGrandTotal = sale.GrandTotal;
            LastUnits = units;

            var summary = BuildPaymentSummary(split, sale.GrandTotal);
            var change = tendered - total;
            if (change > 0.005m)
            {
                summary += $"  •  Change ₹{change:0.00}";
            }

            LastPaymentSummary = summary;
            StatusMessage = "Sale completed successfully";
            ResetTender();
            CustomerPhone = string.Empty;
            SelectedPaymentMethod = "CASH";
            OnCartChanged();
            return true;
        }
        catch (Exception ex)
        {
            StatusMessage = $"Error: {ex.Message}";
            return false;
        }
    }

    public async Task PrintLastCompletedSaleAsync()
    {
        if (_lastCompletedSale is null)
        {
            StatusMessage = "No completed sale is available to print.";
            return;
        }

        var printed = await _billing.ReprintReceiptAsync(_lastCompletedSale);
        StatusMessage = printed
            ? $"Printed {_lastCompletedSale.BillNo}."
            : "Sale saved, but no receipt printer is configured.";
    }

    private bool ValidatePaymentEntered(out string message)
    {
        message = string.Empty;

        if (Tendered <= 0.005m)
        {
            message = SelectedPaymentMethod switch
            {
                "CASH" => "Enter the cash received amount before printing (press . to jump here).",
                "UPI" => "Enter the UPI amount before printing (press .. to jump here).",
                "CARD" => "Enter the card amount before printing.",
                _ => "Enter the payment amount before printing.",
            };
            PaymentEntryRequired?.Invoke(SelectedPaymentMethod);
            return false;
        }

        // No khata — underpayment blocks the sale.
        if (Tendered < GrandTotal - 0.005m)
        {
            message = $"Collected ₹{Tendered:0.00} is less than bill ₹{GrandTotal:0.00}.";
            return false;
        }

        return true;
    }

    /// <summary>Raised so the view can focus the offending amount box.</summary>
    public event Action<string>? PaymentEntryRequired;

    public void OnCartChanged()
    {
        OnPropertyChanged(nameof(ItemCount));
        OnPropertyChanged(nameof(Subtotal));
        OnPropertyChanged(nameof(GstTotal));
        OnPropertyChanged(nameof(Items));
        OnPropertyChanged(nameof(GrandTotal));
        OnPropertyChanged(nameof(Discount));
        OnPropertyChanged(nameof(TotalUnits));
        OnPropertyChanged(nameof(RemainingText));
        OnPropertyChanged(nameof(HasShortfall));
        OnPropertyChanged(nameof(PrimaryActionText));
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
        _onlineDirty = false;
        _onlineAmount = 0m;
        OnPropertyChanged(nameof(ReceivedAmount));
        OnPropertyChanged(nameof(OnlineAmount));
    }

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

        return parts.Count == 0 ? "—" : string.Join("  •  ", parts);
    }
}
