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
    private DashboardView? _dash;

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
        _billingView ??= new BillingView(_auth, _billingVm);
        MainContent.Content = _billingView;
        _billingView.FocusSearch();
    }

    /// <summary>Logout hook for views that live outside the shell.</summary>
    public void LogoutFromShell() => Logout();

    /// <summary>
    /// Role routing: privileged roles get the ERP dashboard only; everyone
    /// else lands directly in the kirana billing counter. Offline there is no
    /// dashboard to show, so everyone gets the till.
    /// </summary>
    private void ShowAfterLogin()
    {
        if (CanAccessDashboard(_auth.Role) && !_auth.IsOffline)
        {
            var api = _services.GetRequiredService<SMart.POS.Networking.ApiClient>();
            var dash = new DashboardView(_auth, Logout, api);
            _dash = dash;
            MainContent.Content = dash;
        }
        else
        {
            ShowBilling();
        }
    }

    /// <summary>Roles that manage the store see the ERP dashboard only.</summary>
    public static bool CanAccessDashboard(string? role) =>
        role is "OWNER" or "ADMIN" or "MANAGER" or "ACCOUNTANT" or "INVENTORY_MANAGER";

    private void Logout()
    {
        // Wipe the embedded dashboard's SSO tokens before the view goes away.
        _dash?.ClearDashboardSession();
        _dash = null;
        _auth.Logout();
        MainContent.Content = null;
        ShowLogin();
    }

    private void Window_PreviewKeyDown(object sender, KeyEventArgs e)
    {
        if (MainContent.Content is not BillingView billing || _billingVm is null)
        {
            return;
        }

        // ── Function-key shortcuts (tunneling — beats DataGrid/TextBox internal handling) ──
        switch (e.Key)
        {
            case Key.F2:
                e.Handled = true;
                billing.HoldOrShowHeld();
                return;
            case Key.F3:
                e.Handled = true;
                _billingVm.ToggleOnlineMethod();
                billing.JumpToOnlinePayment();
                return;
            case Key.F6:
                e.Handled = true;
                _billingVm.ClearCart();
                return;
            case Key.F4:
                e.Handled = true;
                _billingVm.NewBill();
                return;
            case Key.F5:
                e.Handled = true;
                _billingVm.ToggleReturnMode();
                billing.FocusSearch();
                return;
            case Key.F7:
                e.Handled = true;
                billing.ShowRecentBills();
                return;
            case Key.F9:
                e.Handled = true;
                billing.JumpToCashPayment();
                return;
            case Key.F12:
                e.Handled = true;
                billing.FocusSearch();
                return;
            case Key.H when Keyboard.Modifiers == ModifierKeys.Control:
                e.Handled = true;
                billing.ShowHeldBills();
                return;
            case Key.R when Keyboard.Modifiers == ModifierKeys.Control:
                e.Handled = true;
                billing.ShowRecentBills();
                return;
            case Key.Escape:
                if (_billingVm.ShowReceipt)
                {
                    e.Handled = true;
                    _billingVm.CloseReceipt();
                    return;
                }
                if (_billingVm.SearchText.Length > 0)
                {
                    e.Handled = true;
                    _billingVm.SearchText = string.Empty;
                    billing.FocusSearch();
                    return;
                }
                break;
        }

        // Don't feed the scanner while a modal receipt is up.
        if (_billingVm.ShowReceipt)
        {
            return;
        }

        // When the cashier is editing any text box (search, qty, discount,
        // phone, tender), keys belong to that box — let them flow natively.
        // A scanner burst fired while the search box is focused still works:
        // the wedge types into it and its trailing Enter triggers AddItem.
        if (Keyboard.FocusedElement is System.Windows.Controls.TextBox)
        {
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

        if (Keyboard.Modifiers == ModifierKeys.None && KeyToChar.TryGetValue(e.Key, out var ch))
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
