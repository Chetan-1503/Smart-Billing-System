using System.Windows;
using System.Windows.Input;
using Microsoft.Extensions.DependencyInjection;
using SMart.POS.Hardware;
using SMart.POS.Hardware.Scanners;
using SMart.POS.Infrastructure;
using SMart.POS.ViewModels;
using SMart.POS.Views;

namespace SMart.POS;

public partial class MainWindow : Window
{
    private readonly IServiceProvider _services;
    private readonly AuthService _auth;
    private readonly KeyboardWedgeBarcodeScanner _scanner;
    private BillingView? _billingView;
    private BillingViewModel? _billingVm;

    public MainWindow(IServiceProvider services, AuthService auth, IBarcodeScanner scanner)
    {
        InitializeComponent();
        _services = services;
        _auth = auth;
        _scanner = scanner as KeyboardWedgeBarcodeScanner ?? throw new InvalidOperationException(
            "Only the keyboard-wedge scanner is wired for key forwarding.");

        ShowLogin();
    }

    private void ShowLogin()
    {
        var vm = new LoginViewModel(_auth, ShowAfterLogin);
        MainContent.Content = new LoginView { DataContext = vm };
    }

    private void ShowBilling()
    {
        _billingVm ??= _services.GetRequiredService<BillingViewModel>();
        _billingView ??= new BillingView { DataContext = _billingVm };
        MainContent.Content = _billingView;
        _billingView.FocusSearch();
    }

    /// <summary>
    /// Single-app routing: privileged roles get the full ERP shell
    /// (native POS + embedded admin dashboard), everyone else goes straight to POS.
    /// </summary>
    private void ShowAfterLogin()
    {
        if (ShellView.CanAccessDashboard(_auth.Role))
        {
            _billingVm ??= _services.GetRequiredService<BillingViewModel>();
            _billingView ??= new BillingView { DataContext = _billingVm };
            var shell = new ShellView(_auth, _billingView, Logout);
            MainContent.Content = shell;
            _billingView.FocusSearch();
        }
        else
        {
            ShowBilling();
        }
    }

    private void Logout()
    {
        _auth.Logout();
        MainContent.Content = null;
        ShowLogin();
    }

    private void Window_PreviewKeyDown(object sender, KeyEventArgs e)
    {
        if (MainContent.Content is not BillingView)
        {
            return;
        }

        if (e.Key == Key.F9)
        {
            e.Handled = true;
            _ = _billingVm?.CompleteSaleAsync();
            return;
        }

        _scanner.Start();

        if (e.Key == Key.Enter)
        {
            e.Handled = _scanner.FeedEnter();
            return;
        }

        if (e.Key == Key.Back)
        {
            e.Handled = _scanner.FeedBackspace();
            return;
        }

        if (KeyToChar.TryGetValue(e.Key, out var ch))
        {
            e.Handled = _scanner.Feed(ch);
        }
    }

    private static readonly Dictionary<Key, char> KeyToChar = new()
    {
        [Key.D0] = '0', [Key.D1] = '1', [Key.D2] = '2', [Key.D3] = '3', [Key.D4] = '4',
        [Key.D5] = '5', [Key.D6] = '6', [Key.D7] = '7', [Key.D8] = '8', [Key.D9] = '9',
        [Key.NumPad0] = '0', [Key.NumPad1] = '1', [Key.NumPad2] = '2', [Key.NumPad3] = '3',
        [Key.NumPad4] = '4', [Key.NumPad5] = '5', [Key.NumPad6] = '6', [Key.NumPad7] = '7',
        [Key.NumPad8] = '8', [Key.NumPad9] = '9',
        [Key.A] = 'A', [Key.B] = 'B', [Key.C] = 'C', [Key.D] = 'D', [Key.E] = 'E',
        [Key.F] = 'F', [Key.G] = 'G', [Key.H] = 'H', [Key.I] = 'I', [Key.J] = 'J',
        [Key.K] = 'K', [Key.L] = 'L', [Key.M] = 'M', [Key.N] = 'N', [Key.O] = 'O',
        [Key.P] = 'P', [Key.Q] = 'Q', [Key.R] = 'R', [Key.S] = 'S', [Key.T] = 'T',
        [Key.U] = 'U', [Key.V] = 'V', [Key.W] = 'W', [Key.X] = 'X', [Key.Y] = 'Y',
        [Key.Z] = 'Z',
        [Key.OemMinus] = '-', [Key.Subtract] = '-',
    };
}