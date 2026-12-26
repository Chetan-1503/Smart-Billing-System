using Microsoft.Extensions.DependencyInjection;
using SMart.POS.Application;
using SMart.POS.Application.Billing;
using SMart.POS.Application.Cart;
using SMart.POS.Application.Catalog;
using SMart.POS.Application.Returns;
using SMart.POS.Hardware;
using SMart.POS.Hardware.Printing;
using SMart.POS.Hardware.Scanners;
using SMart.POS.LocalDatabase;
using SMart.POS.LocalDatabase.Repositories;
using SMart.POS.Networking;
using SMart.POS.Synchronization;

namespace SMart.POS.Infrastructure;

public static class DependencyInjection
{
    public static IServiceCollection AddPosServices(this IServiceCollection services)
    {
        var dataDir = Path.Combine(
            Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),
            "S-Mart");
        Directory.CreateDirectory(dataDir);

        services.AddSingleton(new SqliteConnectionFactory(Path.Combine(dataDir, "pos.db")));
        services.AddSingleton<PosConfigRepository>();
        services.AddSingleton<IProductRepository, ProductRepository>();
        services.AddSingleton<ISaleRepository, SaleRepository>();
        services.AddSingleton<ISyncQueueRepository, SyncQueueRepository>();
        services.AddSingleton<IPosConfigRepository>(sp => sp.GetRequiredService<PosConfigRepository>());

        services.AddSingleton<CartService>();
        services.AddSingleton<ProductCatalogService>();
        services.AddSingleton<IBarcodeScanner, KeyboardWedgeBarcodeScanner>();
        services.AddSingleton<ICashDrawer, NullCashDrawer>();
        services.AddSingleton<ILabelPrinter, NullLabelPrinter>();
        services.AddSingleton<ICustomerDisplay, NullCustomerDisplay>();
        services.AddSingleton<IReceiptPrinter>(sp =>
        {
            var config = sp.GetRequiredService<IPosConfigRepository>();
            var loaded = config.LoadAsync().GetAwaiter().GetResult();
            return string.IsNullOrWhiteSpace(loaded.ReceiptPrinterName)
                ? new NullReceiptPrinter()
                : new RawReceiptPrinter(loaded.ReceiptPrinterName);
        });

        services.AddSingleton(sp =>
        {
            var config = sp.GetRequiredService<IPosConfigRepository>();
            var loaded = config.LoadAsync().GetAwaiter().GetResult();
            return new ApiClient(loaded.ApiBaseUrl);
        });

        services.AddSingleton<BillingService>();
        services.AddSingleton<ReturnService>();
        services.AddSingleton<IHeldBillRepository, HeldBillRepository>();
        services.AddSingleton<IOfflineLoginRepository, OfflineLoginRepository>();
        services.AddSingleton<AuthService>();
        services.AddSingleton<ICurrentUser>(sp => sp.GetRequiredService<AuthService>());
        services.AddSingleton<SyncEngine>();

        return services;
    }
}
