using System.Windows;
using System.Windows.Controls;
using Microsoft.Web.WebView2.Core;
using SMart.POS.Infrastructure;

namespace SMart.POS.Views;

public partial class ShellView : UserControl
{
    private readonly AuthService _auth;
    private readonly Action _onLogout;
    private bool _dashboardInitialized;
    private bool _showingDashboard;

    public const string DashboardUrlDefault = "http://localhost:4173/";

    public ShellView(AuthService auth, UserControl posContent, Action onLogout)
    {
        InitializeComponent();
        _auth = auth;
        _onLogout = onLogout;
        PosHost.Content = posContent;
        UserChip.Text = $"{_auth.Username} · {PresentRole(_auth.Role)}";
        Loaded += async (_, _) => await InitializeDashboardAsync();
    }

    private static string PresentRole(string? role) =>
        string.IsNullOrWhiteSpace(role) ? "EMPLOYEE" : role.ToUpperInvariant();

    /// <summary>
    /// Roles that see the full ERP dashboard; everyone else lands directly in POS.
    /// </summary>
    public static bool CanAccessDashboard(string? role) =>
        role is "OWNER" or "ADMIN" or "MANAGER" or "ACCOUNTANT" or "INVENTORY_MANAGER";

    private async Task InitializeDashboardAsync()
    {
        if (_dashboardInitialized || !CanAccessDashboard(_auth.Role))
        {
            DashboardTab.Visibility = CanAccessDashboard(_auth.Role)
                ? Visibility.Visible
                : Visibility.Collapsed;
            return;
        }

        try
        {
            DashboardLoading.Visibility = Visibility.Visible;
            var env = await CoreWebView2Environment.CreateAsync();
            await DashboardWeb.EnsureCoreWebView2Async(env);
            DashboardWeb.CoreWebView2.Profile.ClearBrowsingDataAsync();
            DashboardWeb.CoreWebView2.Settings.AreDefaultContextMenusEnabled = false;
            DashboardWeb.CoreWebView2.Settings.IsStatusBarEnabled = false;
            DashboardWeb.CoreWebView2.NewWindowRequested += (_, e) => e.Handled = true;
            DashboardWeb.Source = new Uri(DashboardUrlFromEnv());
            _dashboardInitialized = true;
        }
        catch (Exception ex)
        {
            DashboardError.Text = $"Could not load the embedded dashboard ({ex.Message}). " +
                                  "POS billing keeps working offline — start the admin UI service to enable this tab.";
            DashboardError.Visibility = Visibility.Visible;
        }
        finally
        {
            DashboardLoading.Visibility = _dashboardInitialized && _showingDashboard
                ? Visibility.Collapsed
                : Visibility.Visible;
        }
    }

    private static string DashboardUrlFromEnv()
    {
        var url = Environment.GetEnvironmentVariable("SMART_DASHBOARD_URL");
        return string.IsNullOrWhiteSpace(url) ? DashboardUrlDefault : url!;
    }

    private void PosTab_Click(object sender, RoutedEventArgs e) => ShowPos();

    private void DashboardTab_Click(object sender, RoutedEventArgs e) => ShowDashboard();

    public void ShowPos()
    {
        _showingDashboard = false;
        PosHost.Visibility = Visibility.Visible;
        DashboardWeb.Visibility = Visibility.Collapsed;
        DashboardLoading.Visibility = Visibility.Collapsed;
        PosTab.Style = (Style)FindResource("ShellTabActive");
        DashboardTab.Style = (Style)FindResource("ShellTab");
    }

    public void ShowDashboard()
    {
        if (!_dashboardInitialized)
        {
            _ = InitializeDashboardAsync();
        }

        _showingDashboard = true;
        PosHost.Visibility = Visibility.Collapsed;
        DashboardWeb.Visibility = _dashboardInitialized ? Visibility.Visible : Visibility.Collapsed;
        DashboardLoading.Visibility = _dashboardInitialized ? Visibility.Collapsed : Visibility.Visible;
        PosTab.Style = (Style)FindResource("ShellTab");
        DashboardTab.Style = (Style)FindResource("ShellTabActive");
    }

    private void Logout_Click(object sender, RoutedEventArgs e)
    {
        _onLogout();
    }
}
