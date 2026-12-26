using System.Windows;
using Microsoft.Extensions.DependencyInjection;
using SMart.POS.Infrastructure;
using SMart.POS.LocalDatabase;
using SMart.POS.Synchronization;
using SMart.POS.Theming;
using SMart.POS.ViewModels;

namespace SMart.POS;

public partial class App : System.Windows.Application
{
    public static ServiceProvider Services { get; private set; } = default!;

    protected override void OnStartup(System.Windows.StartupEventArgs e)
    {
        base.OnStartup(e);

        ThemeService.ApplySaved();

        // Bring the API + admin panel up in the background (no-ops if already running).
        System.Threading.Tasks.Task.Run(() => BackendLauncher.LaunchAll());

        var services = new ServiceCollection();
        services.AddPosServices();
        services.AddSingleton<MainWindow>();
        services.AddSingleton<BillingViewModel>();
        Services = services.BuildServiceProvider();

        Services.GetRequiredService<SqliteConnectionFactory>().Initialize();

        var syncEngine = Services.GetRequiredService<SyncEngine>();
        syncEngine.Reconnect = Services.GetRequiredService<AuthService>().ReconnectAsync;
        syncEngine.Start();

        var window = Services.GetRequiredService<MainWindow>();
        MainWindow = window;
        window.Show();
    }

    protected override void OnExit(System.Windows.ExitEventArgs e)
    {
        Services.GetRequiredService<SyncEngine>().Stop();
        base.OnExit(e);
    }
}
