using System.Globalization;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Data;
using System.Windows.Input;
using System.Windows.Media;
using System.Windows.Threading;
using SMart.POS.Domain.Entities;
using SMart.POS.Infrastructure;
using SMart.POS.Theming;
using SMart.POS.ViewModels;

namespace SMart.POS.Views;

public partial class BillingView : UserControl
{
    private BillingViewModel? _vm;
    private readonly AuthService? _auth;
    private readonly DispatcherTimer _clock = new() { Interval = TimeSpan.FromSeconds(1) };

    /// <summary>Gives a lone "." a moment to become ".." before jumping to Cash.</summary>
    private readonly DispatcherTimer _dotTimer =
        new() { Interval = TimeSpan.FromMilliseconds(350) };

    public BillingView()
    {
        InitializeComponent();
        DataContextChanged += (_, _) =>
        {
            if (_vm is not null)
            {
                _vm.PaymentEntryRequired -= Vm_PaymentEntryRequired;
            }

            _vm = DataContext as BillingViewModel;
            if (_vm is not null)
            {
                _vm.PaymentEntryRequired += Vm_PaymentEntryRequired;
            }
        };
        Loaded += (_, _) =>
        {
            UpdateThemeToggle();
            BuildAccentSwatches();
            UpdateClock(null, null!);
            FocusSearch();
        };
        _clock.Tick += UpdateClock;
        _clock.Start();
        _dotTimer.Tick += (_, _) =>
        {
            _dotTimer.Stop();
            if (SearchBox.Text == ".")
            {
                SearchBox.Clear();
                JumpToCashPayment();
            }
        };
    }

    public BillingView(AuthService auth, BillingViewModel vm) : this()
    {
        _auth = auth;
        DataContext = vm;
        CashierName.Text = string.IsNullOrWhiteSpace(auth.Username) ? "cashier" : auth.Username;
        CashierRole.Text = PresentRole(auth.Role);
    }

    private static string PresentRole(string? role) =>
        string.IsNullOrWhiteSpace(role) ? "Cashier" : role.ToUpperInvariant();

    public void FocusSearch() => SearchBox.Focus();

    // ── Clock ────────────────────────────────────────────────────────────────

    private void UpdateClock(object? sender, EventArgs e) =>
        HeaderClock.Text = DateTime.Now.ToString("ddd, dd MMM yyyy  ·  HH:mm:ss");

    // ── "." / ".." payment jumps ─────────────────────────────────────────────
    //
    //   .   → cash received box
    //   ..  → online (UPI / card) amount box

    private void SearchBox_TextChanged(object sender, TextChangedEventArgs e)
    {
        var text = SearchBox.Text;
        if (text == "..")
        {
            _dotTimer.Stop();
            SearchBox.Clear();
            JumpToOnlinePayment();
        }
        else if (text == ".")
        {
            // Wait briefly: the cashier may be typing a second dot.
            _dotTimer.Stop();
            _dotTimer.Start();
        }
        else
        {
            _dotTimer.Stop();
        }
    }

    public void JumpToCashPayment()
    {
        if (_vm is not null && _vm.SelectedPaymentMethod != "CASH")
        {
            _vm.SelectedPaymentMethod = "CASH";
        }

        FocusAmountBox(CashAmountBox);
    }

    public void JumpToOnlinePayment()
    {
        if (_vm is not null && _vm.SelectedPaymentMethod is not ("UPI" or "CARD"))
        {
            _vm.SelectedPaymentMethod = "UPI";
        }

        FocusAmountBox(OnlineAmountBox);
    }

    private void Vm_PaymentEntryRequired(string method)
    {
        if (method == "CASH")
        {
            JumpToCashPayment();
        }
        else
        {
            JumpToOnlinePayment();
        }
    }

    private static void FocusAmountBox(System.Windows.Controls.TextBox box)
    {
        box.Focus();
        box.SelectAll();
    }

    // ── Search / header actions ──────────────────────────────────────────────

    private void SearchBox_KeyDown(object sender, KeyEventArgs e)
    {
        if (e.Key == Key.Enter && !e.Handled)
        {
            _ = _vm?.AddItemAsync();
        }
    }

    private void NewBill_Click(object sender, RoutedEventArgs e) => _vm?.NewBill();

    private void HoldBill_Click(object sender, RoutedEventArgs e) => _vm?.HoldBill();

    private void HeldBills_Click(object sender, RoutedEventArgs e) => ShowHeldBills();

    private void RecentBills_Click(object sender, RoutedEventArgs e) => ShowRecentBills();

    private void Return_Click(object sender, RoutedEventArgs e) => ShowDirectReturnDialog();

    public void ShowDirectReturnDialog()
    {
        var vm = _vm;
        if (vm is null)
        {
            return;
        }

        if (vm.Items.Any())
        {
            vm.StatusMessage = "Finish or clear the current bill before starting a return.";
            return;
        }

        vm.ToggleReturnMode();

        var dlg = new Window
        {
            Title = "DIRECT ITEM RETURN",
            Width = 520,
            Height = 390,
            WindowStartupLocation = WindowStartupLocation.CenterOwner,
            Owner = Window.GetWindow(this),
            Background = (Brush)FindResource("BgBase"),
            ResizeMode = ResizeMode.NoResize,
        };

        var host = new StackPanel { Margin = new Thickness(20) };
        dlg.Content = host;
        host.Children.Add(new TextBlock
        {
            Text = "Scan or search the returned product. No bill number is required.",
            Foreground = (Brush)FindResource("TextSecondary"),
            FontSize = 13,
            Margin = new Thickness(0, 0, 0, 12),
        });

        var search = new TextBox
        {
            Style = (Style)FindResource("DarkTextBox"),
            FontSize = 15,
            Height = 38,
            Tag = "Barcode or product name",
        };
        host.Children.Add(search);

        var find = new Button
        {
            Content = "FIND PRODUCT",
            Style = (Style)FindResource("BtnPrimary"),
            Margin = new Thickness(0, 8, 0, 12),
            Padding = new Thickness(14, 8, 14, 8),
            HorizontalAlignment = HorizontalAlignment.Left,
        };
        host.Children.Add(find);

        var selected = new TextBlock
        {
            Foreground = (Brush)FindResource("TextPrimary"),
            FontSize = 14,
            TextWrapping = TextWrapping.Wrap,
            Margin = new Thickness(0, 0, 0, 10),
        };
        host.Children.Add(selected);

        var qtyGrid = new Grid { Margin = new Thickness(0, 0, 0, 8) };
        qtyGrid.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
        qtyGrid.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(12) });
        qtyGrid.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
        host.Children.Add(qtyGrid);

        var qty = new TextBox
        {
            Text = "1",
            Style = (Style)FindResource("DarkTextBox"),
            FontSize = 15,
        };
        qtyGrid.Children.Add(qty);
        Grid.SetColumn(qty, 0);

        var reason = new TextBox
        {
            Style = (Style)FindResource("DarkTextBox"),
            FontSize = 13,
            Tag = "Reason (optional)",
        };
        qtyGrid.Children.Add(reason);
        Grid.SetColumn(reason, 2);

        var actions = new StackPanel { Orientation = Orientation.Horizontal, HorizontalAlignment = HorizontalAlignment.Right };
        host.Children.Add(actions);
        var cancel = new Button
        {
            Content = "CANCEL",
            Style = (Style)FindResource("BtnGhost"),
            Padding = new Thickness(16, 8, 16, 8),
            Margin = new Thickness(0, 0, 8, 0),
        };
        var process = new Button
        {
            Content = "ADD BACK TO STOCK",
            Style = (Style)FindResource("BtnPrimary"),
            Padding = new Thickness(16, 8, 16, 8),
            IsEnabled = false,
        };
        actions.Children.Add(cancel);
        actions.Children.Add(process);

        async Task FindAsync()
        {
            if (await vm.FindReturnProductAsync(search.Text))
            {
                selected.Text = $"Selected: {vm.ReturnProduct?.Name}\nSKU: {vm.ReturnProduct?.Sku} · Current stock: {vm.ReturnProduct?.StockQuantity}";
                process.IsEnabled = true;
                qty.Focus();
                qty.SelectAll();
            }
            else
            {
                selected.Text = vm.StatusMessage;
                process.IsEnabled = false;
            }
        }

        find.Click += async (_, _) => await FindAsync();
        search.KeyDown += async (_, e) =>
        {
            if (e.Key == Key.Enter)
            {
                e.Handled = true;
                await FindAsync();
            }
        };
        cancel.Click += (_, _) =>
        {
            vm.CancelReturn();
            dlg.Close();
        };
        process.Click += async (_, _) =>
        {
            if (!int.TryParse(qty.Text, out var quantity) || quantity <= 0)
            {
                selected.Text = "Enter a valid quantity greater than zero.";
                return;
            }

            vm.ReturnQuantity = quantity;
            vm.ReturnReason = reason.Text;
            await vm.ProcessReturnAsync();
            if (vm.ReturnProduct is null)
            {
                dlg.Close();
            }
        };

        dlg.Closed += (_, _) =>
        {
            if (vm.IsReturnMode)
            {
                vm.CancelReturn();
            }
        };
        dlg.ShowDialog();
    }

    private void Logout_Click(object sender, RoutedEventArgs e)
    {
        if (Window.GetWindow(this) is MainWindow owner)
        {
            owner.LogoutFromShell();
        }
    }

    // ── Held bills (Ctrl+H / F10 list) ───────────────────────────────────────

    public void ShowHeldBills()
    {
        var vm = _vm;
        if (vm is null || vm.HeldBills.Count == 0)
        {
            if (vm is not null)
            {
                vm.StatusMessage = "No held bills.";
            }
            return;
        }

        var dlg = BuildListDialog("HELD BILLS", "Restore");
        foreach (var held in vm.HeldBills)
        {
            var captured = held;
            var row = AddDialogRow(dlg,
                $"{captured.Label}{(string.IsNullOrWhiteSpace(captured.Phone) ? "" : $" · {captured.Phone}")}");
            row.Actions.Children.Clear();

            var restore = new Button { Content = "Restore", Style = (Style)FindResource("BtnPrimary") };
            restore.Click += (_, _) => { vm.RestoreHeld(captured); dlg.Close(); };

            var discard = new Button { Content = "Discard", Style = (Style)FindResource("BtnDangerGhost") };
            discard.Click += (_, _) =>
            {
                vm.DeleteHeld(captured);
                row.Panel.Visibility = Visibility.Collapsed;
            };

            row.Actions.Children.Add(discard);
            row.Actions.Children.Add(restore);
        }

        dlg.ShowDialog();
    }

    // ── Recent bills (Ctrl+R) ────────────────────────────────────────────────

    public async void ShowRecentBills()
    {
        var vm = _vm;
        if (vm is null)
        {
            return;
        }

        List<Sale> recent;
        try
        {
            recent = await vm.GetRecentSalesAsync();
        }
        catch (Exception ex)
        {
            vm.StatusMessage = $"Could not load bills: {ex.Message}";
            return;
        }

        if (recent.Count == 0)
        {
            vm.StatusMessage = "No bills saved on this counter yet.";
            return;
        }

        var dlg = BuildListDialog("RECENT BILLS — CLICK PRINT TO REPRINT", "Print");
        foreach (var sale in recent.Take(15))
        {
            var captured = sale;
            var pay = sale.PaymentSplit.Cash > 0 ? "Cash"
                : sale.PaymentSplit.Upi > 0 ? "UPI"
                : sale.PaymentSplit.Card > 0 ? "Card"
                : "Credit";
            var row = AddDialogRow(dlg,
                $"{sale.BillNo}   ·   {sale.CreatedAt.LocalDateTime:dd MMM HH:mm}   ·   {pay}   ·   ₹{sale.GrandTotal:0.00}");
            row.Actions.Children.Clear();

            var print = new Button { Content = "PRINT", Style = (Style)FindResource("BtnPrimary") };
            print.Click += (_, _) => _ = vm.ReprintBillAsync(captured);

            row.Actions.Children.Add(print);
        }

        dlg.ShowDialog();
    }

    private sealed record DialogRow(Border Panel, StackPanel Actions);

    private Window BuildListDialog(string title, string _)
    {
        var dlg = new Window
        {
            Title = title,
            Width = 560,
            Height = 460,
            WindowStartupLocation = WindowStartupLocation.CenterOwner,
            Owner = Window.GetWindow(this),
            Background = (Brush)FindResource("BgBase"),
        };

        var host = new StackPanel { Margin = new Thickness(14) };
        dlg.Content = new ScrollViewer { Content = host, VerticalScrollBarVisibility = ScrollBarVisibility.Auto };
        dlg.Tag = host;
        return dlg;
    }

    private DialogRow AddDialogRow(Window dlg, string text)
    {
        var host = (StackPanel)dlg.Tag;
        var panel = new Border
        {
            Background = (Brush)FindResource("Surface"),
            CornerRadius = new CornerRadius(7),
            Padding = new Thickness(12, 9, 12, 9),
            Margin = new Thickness(0, 0, 0, 8),
        };
        var inner = new DockPanel();
        var actions = new StackPanel { Orientation = Orientation.Horizontal };
        DockPanel.SetDock(actions, Dock.Right);
        inner.Children.Add(actions);
        inner.Children.Add(new TextBlock
        {
            Text = text,
            FontSize = 13,
            VerticalAlignment = VerticalAlignment.Center,
            Foreground = (Brush)FindResource("TextPrimary"),
        });
        panel.Child = inner;
        host.Children.Add(panel);
        return new DialogRow(panel, actions);
    }

    // ── Theme ────────────────────────────────────────────────────────────────

    private void ThemeToggle_Click(object sender, RoutedEventArgs e)
    {
        ThemeService.ToggleMode();
        UpdateThemeToggle();
        BuildAccentSwatches();
    }

    private void AccentButton_Click(object sender, RoutedEventArgs e)
    {
        BuildAccentSwatches();
        AccentPopup.IsOpen = !AccentPopup.IsOpen;
    }

    private void UpdateThemeToggle()
    {
        ThemeToggle.Content = ThemeService.Mode == UiThemeMode.Dark ? "☀" : "🌙";
    }

    private void BuildAccentSwatches()
    {
        AccentSwatchPanel.Children.Clear();

        foreach (var preset in ThemeService.Accents)
        {
            var selected = preset.Name == ThemeService.AccentName;
            var swatch = new Border
            {
                Width = 26,
                Height = 26,
                CornerRadius = new CornerRadius(13),
                Background = new LinearGradientBrush(preset.Primary, preset.Secondary, 45d),
                Cursor = Cursors.Hand,
                Margin = new Thickness(4, 0, 4, 0),
                BorderBrush = selected ? Brushes.White : Brushes.Transparent,
                BorderThickness = new Thickness(selected ? 2 : 0),
                ToolTip = preset.Name,
            };

            var name = preset.Name;
            swatch.MouseLeftButtonDown += (_, _) =>
            {
                ThemeService.SetAccent(name);
                BuildAccentSwatches();
                AccentPopup.IsOpen = false;
            };

            AccentSwatchPanel.Children.Add(swatch);
        }
    }
}

/// <summary>DataGrid AlternationIndex → human 1-based row number.</summary>
public sealed class PlusOneConverter : IValueConverter
{
    public object Convert(object value, Type targetType, object parameter, CultureInfo culture) =>
        value is int i ? (i + 1).ToString() : "";

    public object ConvertBack(object value, Type targetType, object parameter, CultureInfo culture) =>
        throw new NotSupportedException();
}
