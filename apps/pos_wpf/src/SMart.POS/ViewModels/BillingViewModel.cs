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
        ClearCartCommand = new RelayCommand(_cart.Clear);

        _scanner.BarcodeScanned += (_, barcode) => _ = HandleBarcodeAsync(barcode);
    }

    public IReadOnlyCollection<CartItem> Items => _cart.Items;

    public string SearchText
    {
        get => _searchText;
        set => SetProperty(ref _searchText, value);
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

    public decimal GrandTotal => _cart.GrandTotal;
    public decimal Cgst => _cart.CgstAmount;
    public decimal Sgst => _cart.SgstAmount;
    public decimal Discount => _cart.TotalDiscount;

    public ICommand AddItemCommand { get; }
    public ICommand CompleteSaleCommand { get; }
    public ICommand ClearCartCommand { get; }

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

    public async Task CompleteSaleAsync()
    {
        try
        {
            var split = new PaymentSplit(Cash, Card, Upi, Credit);
            var sale = await _billing.CompleteSaleAsync(
                split,
                string.IsNullOrWhiteSpace(CustomerName) ? null : CustomerName,
                string.IsNullOrWhiteSpace(CustomerPhone) ? null : CustomerPhone);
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
    }
}