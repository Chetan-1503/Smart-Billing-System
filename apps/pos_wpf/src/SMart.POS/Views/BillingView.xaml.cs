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

    public void FocusCart()
    {
        if (CartGrid.Items.Count == 0)
        {
            FocusSearch();
            return;
        }

        CartGrid.SelectedIndex = Math.Max(0, CartGrid.SelectedIndex);
        CartGrid.ScrollIntoView(CartGrid.SelectedItem);

        var row = (DataGridRow)CartGrid.ItemContainerGenerator.ContainerFromIndex(CartGrid.SelectedIndex);
        if (row is not null)
        {
            row.MoveFocus(new TraversalRequest(FocusNavigationDirection.First));
        }
        else
        {
            CartGrid.Focus();
        }
    }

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

        SearchResultsPopup.IsOpen = !string.IsNullOrWhiteSpace(text) && SearchResultsList.Items.Count > 0;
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
        if (e.Key == Key.Down && CartGrid.Items.Count > 0)
        {
            e.Handled = true;
            SearchResultsPopup.IsOpen = false;
            FocusCart();
            return;
        }

        if (e.Key == Key.Enter && !e.Handled)
        {
            _ = _vm?.AddItemAsync();
        }
    }

    private void AmountBox_KeyDown(object sender, KeyEventArgs e)
    {
        if (e.Key == Key.Enter)
        {
            e.Handled = true;
            PrimaryAction_Click(sender, e);
        }
    }

    private async void PrimaryAction_Click(object sender, RoutedEventArgs e)
    {
        if (_vm is null)
        {
            return;
        }

        if (_vm.IsReturnMode)
        {
            await _vm.ProcessReturnAsync();
            return;
        }

        if (ShowYesNoPrompt("ANY CHANGES TO DO?", "Return to the cart before completing the sale?", enterMeansYes: false))
        {
            FocusCart();
            return;
        }

        if (!await _vm.CompleteSaleAsync())
        {
            return;
        }

        if (ShowYesNoPrompt("BILL TO PRINT?", "Enter = Yes   ·   Esc = No", enterMeansYes: true))
        {
            await _vm.PrintLastCompletedSaleAsync();
        }
    }

    private bool ShowYesNoPrompt(string title, string message, bool enterMeansYes)
    {
        var result = false;
        var dlg = new Window
        {
            Title = title,
            Width = 430,
            Height = 230,
            WindowStartupLocation = WindowStartupLocation.CenterOwner,
            Owner = Window.GetWindow(this),
            Background = (Brush)FindResource("BgBase"),
            ResizeMode = ResizeMode.NoResize,
            ShowInTaskbar = false,
        };
        var host = new StackPanel { Margin = new Thickness(24) };
        dlg.Content = host;
        host.Children.Add(new TextBlock
        {
            Text = title,
            FontSize = 18,
            FontWeight = FontWeights.Bold,
            Foreground = (Brush)FindResource("TextPrimary"),
            HorizontalAlignment = HorizontalAlignment.Center,
        });
        host.Children.Add(new TextBlock
        {
            Text = message,
            FontSize = 13,
            Foreground = (Brush)FindResource("TextSecondary"),
            HorizontalAlignment = HorizontalAlignment.Center,
            Margin = new Thickness(0, 10, 0, 18),
        });
        var actions = new StackPanel { Orientation = Orientation.Horizontal, HorizontalAlignment = HorizontalAlignment.Center };
        host.Children.Add(actions);
        var no = new Button
        {
            Content = "NO",
            Style = (Style)FindResource("BtnGhost"),
            Width = 120,
            Padding = new Thickness(0, 10, 0, 10),
            Margin = new Thickness(0, 0, 10, 0),
        };
        var yes = new Button
        {
            Content = "YES",
            Style = (Style)FindResource("BtnPrimary"),
            Width = 120,
            Padding = new Thickness(0, 10, 0, 10),
        };
        actions.Children.Add(no);
        actions.Children.Add(yes);
        no.Click += (_, _) => { result = false; dlg.Close(); };
        yes.Click += (_, _) => { result = true; dlg.Close(); };
        dlg.PreviewKeyDown += (_, e) =>
        {
            if (e.Key == Key.Escape)
            {
                e.Handled = true;
                result = false;
                dlg.Close();
            }
            else if (e.Key == Key.Enter)
            {
                e.Handled = true;
                result = enterMeansYes;
                dlg.Close();
            }
        };
        dlg.Loaded += (_, _) => (enterMeansYes ? yes : no).Focus();
        dlg.ShowDialog();
        return result;
    }

    private void SearchResultsList_KeyDown(object sender, KeyEventArgs e)
    {
        if (e.Key == Key.Enter && SearchResultsList.SelectedItem is Product product)
        {
            e.Handled = true;
            _vm?.AddToCart(product);
            SearchResultsPopup.IsOpen = false;
            SearchBox.Clear();
            FocusCart();
        }
    }

    private void SearchResultsList_MouseDoubleClick(object sender, MouseButtonEventArgs e)
    {
        if (SearchResultsList.SelectedItem is Product product)
        {
            _vm?.AddToCart(product);
            SearchResultsPopup.IsOpen = false;
            SearchBox.Clear();
            FocusCart();
        }
    }

    private void CartGrid_KeyDown(object sender, KeyEventArgs e)
    {
        if (e.Key == Key.Escape)
        {
            e.Handled = true;
            FocusSearch();
            return;
        }

        if (_vm is null || CartGrid.SelectedItem is not SMart.POS.Domain.Entities.CartItem item)
        {
            return;
        }

        if (e.Key == Key.Delete)
        {
            e.Handled = true;
            _vm.RemoveItem(item);
            return;
        }

        if (e.Key == Key.Enter)
        {
            e.Handled = true;
            ShowQuantityEditor(item);
        }
    }

    private void ShowQuantityEditor(SMart.POS.Domain.Entities.CartItem item)
    {
        var vm = _vm;
        if (vm is null)
        {
            return;
        }

        var dlg = new Window
        {
            Title = item.Product.IsWeighted ? "EDIT WEIGHT (KG)" : "EDIT QUANTITY",
            Width = 360,
            Height = 210,
            WindowStartupLocation = WindowStartupLocation.CenterOwner,
            Owner = Window.GetWindow(this),
            Background = (Brush)FindResource("BgBase"),
            ResizeMode = ResizeMode.NoResize,
        };
        var host = new StackPanel { Margin = new Thickness(20) };
        dlg.Content = host;
        host.Children.Add(new TextBlock
        {
            Text = item.Product.Name,
            FontSize = 15,
            FontWeight = FontWeights.SemiBold,
            Foreground = (Brush)FindResource("TextPrimary"),
            Margin = new Thickness(0, 0, 0, 10),
        });
        var quantity = new TextBox
        {
            Text = item.Quantity.ToString("0.###", CultureInfo.InvariantCulture),
            Style = (Style)FindResource("DarkTextBox"),
            FontSize = 18,
        };
        host.Children.Add(quantity);
        var save = new Button
        {
            Content = "SAVE QUANTITY",
            Style = (Style)FindResource("BtnPrimary"),
            Padding = new Thickness(14, 9, 14, 9),
            Margin = new Thickness(0, 12, 0, 0),
        };
        host.Children.Add(save);
        void Save()
        {
            if (!decimal.TryParse(quantity.Text, NumberStyles.AllowDecimalPoint, CultureInfo.InvariantCulture, out var value)
                || value <= 0
                || (!item.Product.IsWeighted && value != Math.Floor(value)))
            {
                return;
            }
            vm.ChangeQuantity(item, value);
            dlg.Close();
        }
        save.Click += (_, _) => Save();
        quantity.KeyDown += (_, e) =>
        {
            if (e.Key == Key.Enter)
            {
                e.Handled = true;
                Save();
            }
        };
        dlg.Loaded += (_, _) => { quantity.Focus(); quantity.SelectAll(); };
        dlg.ShowDialog();
        FocusCart();
    }

    private void NewBill_Click(object sender, RoutedEventArgs e) => _vm?.NewBill();

    private void HoldBill_Click(object sender, RoutedEventArgs e) => _vm?.HoldBill();

    private void HoldOrHeld_Click(object sender, RoutedEventArgs e) => HoldOrShowHeld();

    public void HoldOrShowHeld()
    {
        if (_vm is null)
        {
            return;
        }

        if (_vm.Items.Any())
        {
            _vm.HoldBill();
        }
        else
        {
            ShowHeldBills();
        }
    }

    private void HeldBills_Click(object sender, RoutedEventArgs e) => ShowHeldBills();

    private void RecentBills_Click(object sender, RoutedEventArgs e) => ShowRecentBills();

    private void Return_Click(object sender, RoutedEventArgs e)
    {
        _vm?.ToggleReturnMode();
        FocusSearch();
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

public sealed class DecimalZeroToEmptyConverter : IValueConverter
{
    public object Convert(object value, Type targetType, object parameter, CultureInfo culture) =>
        value is decimal amount && amount == 0m ? string.Empty : value?.ToString() ?? string.Empty;

    public object ConvertBack(object value, Type targetType, object parameter, CultureInfo culture) =>
        decimal.TryParse(value?.ToString(), NumberStyles.Number, culture, out var amount)
            ? amount
            : 0m;
}
