using System.Windows;
using System.Windows.Controls;
using Microsoft.Web.WebView2.Core;
using SMart.POS.Infrastructure;

namespace SMart.POS.Views;

/// <summary>
/// Dashboard-only host for privileged roles (OWNER/ADMIN/MANAGER/...).
/// Embeds the React ERP dashboard with single sign-on token handoff.
/// </summary>
public partial class DashboardView : UserControl
{
    private readonly AuthService _auth;
    private readonly SMart.POS.Networking.ApiClient _api;
    private readonly Action _onLogout;

    public const string DashboardUrlDefault = "http://localhost:4173/";

    public DashboardView(AuthService auth, Action onLogout, SMart.POS.Networking.ApiClient api)
    {
        InitializeComponent();
        _auth = auth;
        _api = api ?? throw new ArgumentNullException(nameof(api), "ApiClient is required for dashboard SSO");
        _onLogout = onLogout;
        UserChip.Text = $"{_auth.Username} · {PresentRole(_auth.Role)}";
        Loaded += async (_, _) => await InitializeDashboardAsync();
    }

    /// <summary>Serialize a string as a JavaScript single-quoted literal.</summary>
    private static string JsString(string value) =>
        "'" + value.Replace("\\", "\\\\").Replace("'", "\\'") + "'";

    private static string PresentRole(string? role) =>
        string.IsNullOrWhiteSpace(role) ? "EMPLOYEE" : role.ToUpperInvariant();

    private async Task InitializeDashboardAsync()
    {
        try
        {
            var env = await CoreWebView2Environment.CreateAsync();
            await DashboardWeb.EnsureCoreWebView2Async(env);
            DashboardWeb.CoreWebView2.Settings.AreDefaultContextMenusEnabled = false;
            DashboardWeb.CoreWebView2.Settings.IsStatusBarEnabled = false;
            DashboardWeb.CoreWebView2.NewWindowRequested += (_, e) => e.Handled = true;

            // Single sign-on: seed the dashboard's auth storage with the
            // session's tokens so the React app auto-authenticates.
            var accessToken = _api.AccessToken ?? string.Empty;
            var refreshToken = _api.RefreshToken ?? string.Empty;
            await DashboardWeb.CoreWebView2.AddScriptToExecuteOnDocumentCreatedAsync(
                "try {" +
                $"localStorage.setItem('access_token', {JsString(accessToken)});" +
                $"localStorage.setItem('refresh_token', {JsString(refreshToken)});" +
                "} catch (e) { /* storage unavailable */ }");

            DashboardWeb.Source = new Uri(DashboardUrlFromEnv());
        }
        catch (Exception ex)
        {
            DashboardError.Text = $"Could not load the embedded dashboard ({ex.Message}). " +
                                  "Start the admin UI service (port 4173) and relaunch.";
            DashboardError.Visibility = Visibility.Visible;
        }
        finally
        {
            DashboardLoading.Visibility = Visibility.Collapsed;
        }
    }

    private static string DashboardUrlFromEnv()
    {
        var url = Environment.GetEnvironmentVariable("SMART_DASHBOARD_URL");
        return string.IsNullOrWhiteSpace(url) ? DashboardUrlDefault : url!;
    }

    private void Logout_Click(object sender, RoutedEventArgs e)
    {
        _onLogout();
    }

    /// <summary>
    /// Removes the SSO tokens from the embedded dashboard's storage so a
    /// subsequent login as a different user cannot inherit the old session.
    /// Call before the view is discarded (i.e. from MainWindow.Logout).
    /// </summary>
    public async void ClearDashboardSession()
    {
        try
        {
            await DashboardWeb.CoreWebView2.ExecuteScriptAsync(
                "try { localStorage.removeItem('access_token');" +
                "localStorage.removeItem('refresh_token'); } catch (e) { }");
        }
        catch
        {
            // WebView2 may already be torn down during logout — nothing to do.
        }
    }
}
