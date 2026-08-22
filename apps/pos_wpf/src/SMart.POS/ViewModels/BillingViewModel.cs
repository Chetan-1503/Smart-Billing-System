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
    private string _customerName = string.Empty;
    private string _customerPhone = string.Empty;
    private decimal _cash;
    private decimal _card;
    private decimal _upi;
    private decimal _credit;
    private string _statusMessage = "Ready.";
    private bool _showReceipt;
    private string _lastBillNo = string.Empty;
    private decimal _lastGrandTotal;
    private int _lastUnits;
    private string _lastPaymentSummary = string.Empty;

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
        AddToCartCommand = new ParameterRelayCommand(p => { if (p is Product product) AddToCart(product); });
        IncrementItemCommand = new ParameterRelayCommand(p => { if (p is CartItem item) ChangeQuantity(item, item.Quantity + 1); });
        DecrementItemCommand = new ParameterRelayCommand(p => { if (p is CartItem item) ChangeQuantity(item, item.Quantity - 1); });
        RemoveItemCommand = new ParameterRelayCommand(p => { if (p is CartItem item) RemoveItem(item); });

        _scanner.BarcodeScanned += (_, barcode) => _ = HandleBarcodeAsync(barcode);
        _ = LoadSearchResultsAsync();
    }

    public IReadOnlyCollection<CartItem> Items => _cart.Items;

    public ObservableCollection<Product> SearchResults { get; } = new();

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

    public string CustomerName
    {
        get => _customerName;
        set => SetProperty(ref _customerName, value);
    }

    public string CustomerPhone
    {
        get => _customerPhone;
        set => SetProperty(ref _customerPhone, value);
    }

    public decimal Cash { get => _cash; set => SetProperty(ref _cash, value); }
    public decimal Card { get => _card; set => SetProperty(ref _card, value); }
    public decimal Upi { get => _upi; set => SetProperty(ref _upi, value); }
    public decimal Credit { get => _credit; set => SetProperty(ref _credit, value); }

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

    public decimal GrandTotal => _cart.GrandTotal;
    public decimal Cgst => _cart.CgstAmount;
    public decimal Sgst => _cart.SgstAmount;
    public decimal Discount => _cart.TotalDiscount;
    public int TotalUnits => _cart.TotalUnits;

    public ICommand AddItemCommand { get; }
    public ICommand CompleteSaleCommand { get; }
    public ICommand ClearCartCommand { get; }
    public ICommand CloseReceiptCommand { get; }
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
        OnCartChanged();
    }

    public void CloseReceipt()
    {
        ShowReceipt = false;
        CustomerName = string.Empty;
        CustomerPhone = string.Empty;
        StatusMessage = "Ready.";
    }

    public async Task CompleteSaleAsync()
    {
        if (_cart.IsEmpty || ShowReceipt)
        {
            return;
        }

        try
        {
            var units = _cart.TotalUnits;
            var split = new PaymentSplit(Cash, Card, Upi, Credit);

            var sale = await _billing.CompleteSaleAsync(
                split,
                string.IsNullOrWhiteSpace(CustomerName) ? null : CustomerName,
                string.IsNullOrWhiteSpace(CustomerPhone) ? null : CustomerPhone);

            LastBillNo = sale.BillNo;
            LastGrandTotal = sale.GrandTotal;
            LastUnits = units;
            LastPaymentSummary = BuildPaymentSummary(split, sale.GrandTotal);
            ShowReceipt = true;

            StatusMessage = $"Bill {sale.BillNo} completed: ₹{sale.GrandTotal:0.00}";
            Cash = Card = Upi = Credit = 0m;
            OnCartChanged();
        }
        catch (Exception ex)
        {
            StatusMessage = $"Error: {ex.Message}";
        }
    }

    public void OnCartChanged()
    {
        OnPropertyChanged(nameof(Items));
        OnPropertyChanged(nameof(GrandTotal));
        OnPropertyChanged(nameof(Cgst));
        OnPropertyChanged(nameof(Sgst));
        OnPropertyChanged(nameof(Discount));
        OnPropertyChanged(nameof(TotalUnits));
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
            parts.Add($"Credit ₹{split.Credit:0.00}");
        }

        var change = split.TotalPaid - grandTotal;
        if (change > 0.005m)
        {
            parts.Add($"Change ₹{change:0.00}");
        }

        return parts.Count == 0 ? "—" : string.Join("  •  ", parts);
    }
}
