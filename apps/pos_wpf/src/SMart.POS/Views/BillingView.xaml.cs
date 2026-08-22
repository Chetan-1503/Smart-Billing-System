using System.Windows;
using System.Windows.Controls;
using System.Windows.Input;
using System.Windows.Media;
using SMart.POS.Theming;
using SMart.POS.ViewModels;

namespace SMart.POS.Views;

public partial class BillingView : UserControl
{
    private BillingViewModel? _vm;

    public BillingView()
    {
        InitializeComponent();
        DataContextChanged += (_, _) => _vm = DataContext as BillingViewModel;
        Loaded += (_, _) =>
        {
            UpdateThemeToggle();
            BuildAccentSwatches();
        };
    }

    public void FocusSearch() => SearchBox.Focus();

    private void SearchBox_KeyDown(object sender, KeyEventArgs e)
    {
        if (e.Key == Key.Enter)
        {
            _ = _vm?.AddItemAsync();
        }
    }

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
