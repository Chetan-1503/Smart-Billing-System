using System.Net;
using System.Text;
using System.Text.Json;
using SMart.POS.Application.Billing;
using SMart.POS.Application.Cart;
using SMart.POS.Domain.Entities;
using SMart.POS.Hardware;
using SMart.POS.Hardware.Printing;
using SMart.POS.Infrastructure;
using SMart.POS.LocalDatabase;
using SMart.POS.LocalDatabase.Repositories;
using SMart.POS.Networking;
using SMart.POS.Synchronization;
using Xunit;

namespace SMart.POS.Tests;

/// <summary>The offline promises of the counter, tested on a real SQLite file.</summary>
public sealed class CounterTests : IDisposable
{
    private static readonly Guid Cashier = Guid.NewGuid();

    private readonly string _file = Path.Combine(Path.GetTempPath(), $"pos-{Guid.NewGuid():N}.db");
    private readonly SqliteConnectionFactory _db;
    private readonly ProductRepository _products;
    private readonly SyncQueueRepository _queue;
    private readonly PosConfigRepository _config;
    private readonly CartService _cart = new();
    private readonly BillingService _billing;

    public CounterTests()
    {
        _db = new SqliteConnectionFactory(_file);
        _db.Initialize();
        _products = new ProductRepository(_db);
        _queue = new SyncQueueRepository(_db);
        _config = new PosConfigRepository(_db);
        _billing = new BillingService(_cart, new SaleRepository(_db), _config,
            new NullReceiptPrinter(), new NullCashDrawer(), new NullLabelPrinter(), new NullCustomerDisplay());
    }

    public void Dispose()
    {
        try { File.Delete(_file); } catch (IOException) { /* still open on Windows */ }
    }

    private static Product Rice => new()
    {
        Id = Guid.Parse("11111111-1111-1111-1111-111111111111"), Sku = "RICE", Barcode = "890", Name = "Rice (loose)",
        SellingPrice = 60m, Mrp = 60m, GstRate = 5m, StockQuantity = 10m, IsWeighted = true,
    };

    private async Task<Sale> SellRiceAsync(decimal kilos)
    {
        await _products.UpsertManyAsync(new[] { Rice });
        _cart.Add(Rice, kilos);
        return await _billing.CompleteSaleAsync(new PaymentSplit(cash: _cart.GrandTotal), Cashier, printReceipt: false);
    }

    private SyncEngine Engine(FakeServer server) =>
        new(_queue, _products, _config, new ApiClient("http://server", server) { AccessToken = "a", RefreshToken = "r" });

    [Fact]
    public async Task A_bill_is_queued_numbered_and_taken_from_stock_together()
    {
        var first = await SellRiceAsync(0.350m);
        Assert.Equal(21.00m, first.GrandTotal);
        Assert.Equal(9.65m, (await _products.GetByBarcodeAsync("890"))!.StockQuantity);

        var second = await SellRiceAsync(1m);
        Assert.EndsWith("/000001", first.BillNo);
        Assert.EndsWith("/000002", second.BillNo);

        var pending = await _queue.GetPendingAsync();
        Assert.Equal(2, pending.Count);
        using var payload = JsonDocument.Parse(pending[0].PayloadJson);
        Assert.Equal(Cashier, payload.RootElement.GetProperty("cashier_id").GetGuid());
        Assert.Equal(0.350m, payload.RootElement.GetProperty("items")[0].GetProperty("quantity").GetDecimal());
    }

    [Fact]
    public async Task Only_confirmed_bills_leave_the_queue()
    {
        var good = await SellRiceAsync(1m);
        var bad = await SellRiceAsync(1m);
        var server = new FakeServer(_ => FakeServer.Json(new
        {
            accepted = 2, processed = 1, failed = 1, status = "partial",
            results = new object[]
            {
                new { event_id = good.Id.ToString("N"), status = "processed" },
                new { event_id = bad.Id.ToString("N"), status = "failed", error = "database is busy" },
            },
        }));

        await Engine(server).PushPendingAsync(default);

        var left = Assert.Single(await _queue.GetPendingAsync());
        Assert.Equal(bad.Id.ToString("N"), left.EventId);
        Assert.Equal("database is busy", left.LastError);
        Assert.Equal(1, left.RetryCount);
    }

    [Fact]
    public async Task Catalog_accepts_fractional_stock_from_the_server()
    {
        const string products = """
            {"success":true,"data":[{"id":"22222222-2222-2222-2222-222222222222","sku":"DAL","barcode":null,"name":"Toor dal",
             "mrp":160.0,"cost_price":120.0,"selling_price":150.0,"gst_rate":5.0,"stock_quantity":100.0,"is_weighted":true,
             "hsn_code":"0713","is_active":true}]}
            """;
        await _products.UpsertManyAsync(new[] { Rice });
        var server = new FakeServer(r => FakeServer.Raw(r.RequestUri!.AbsolutePath == "/products" ? products : """{"success":true,"data":[]}"""));

        await Engine(server).PullCatalogAsync(default);

        var dal = await _products.GetByBarcodeAsync("DAL");
        Assert.Equal(100m, dal!.StockQuantity);
        Assert.True(dal.IsWeighted);
        Assert.Null(await _products.GetByBarcodeAsync("RICE")); // no longer on sale
    }

    [Fact]
    public async Task An_expired_session_is_renewed_without_the_cashier_noticing()
    {
        await SellRiceAsync(1m);
        var server = new FakeServer(r => r.RequestUri!.AbsolutePath switch
        {
            "/auth/refresh" => FakeServer.Json(new { access_token = "fresh", refresh_token = "r" }),
            _ when r.Headers.Authorization?.Parameter != "fresh" => new HttpResponseMessage(HttpStatusCode.Unauthorized),
            _ => FakeServer.Json(new { accepted = 1, processed = 0, status = "success", results = Array.Empty<object>() }),
        });
        await Engine(server).PushPendingAsync(default);
        Assert.Contains("/auth/refresh", server.Paths);
        Assert.Equal(2, server.Paths.Count(p => p == "/sync/push"));
    }

    [Fact]
    public async Task Cashiers_can_open_the_till_without_a_network_but_only_with_the_right_password()
    {
        var online = true;
        var accepted = "secret";
        var server = new FakeServer(request =>
        {
            if (!online) throw new HttpRequestException("no route to host");
            var body = request.Content!.ReadAsStringAsync().Result;
            return body.Contains($"\"{accepted}\"")
                ? FakeServer.Json(new { access_token = "a", refresh_token = "r", role = "CASHIER", username = "asha", user_id = Cashier })
                : new HttpResponseMessage(HttpStatusCode.Unauthorized);
        });
        var api = new ApiClient("http://server", server);
        var auth = new AuthService(api, new OfflineLoginRepository(_db));

        online = false;
        Assert.False(await auth.LoginAsync("asha", "secret")); // never seen here before
        online = true;
        Assert.True(await auth.LoginAsync("asha", "secret"));

        online = false;
        api.AccessToken = null;
        Assert.False(await auth.LoginAsync("asha", "wrong"));
        Assert.True(await auth.LoginAsync("asha", "secret"));
        Assert.True(auth.IsOffline);
        Assert.Equal(Cashier, auth.UserId);

        online = true;
        accepted = "changed-by-owner";
        Assert.False(await auth.LoginAsync("asha", "secret"));
        online = false;
        Assert.False(await auth.LoginAsync("asha", "secret")); // revoked online, so offline too
    }

    [Fact]
    public async Task Held_bills_survive_a_restart()
    {
        var held = new HeldBillRecord(Guid.NewGuid(), "18:05", new HeldCart("98", "UPI", new() { new HeldLine("RICE", 0.5m, 0m) }), DateTimeOffset.Now);
        await new HeldBillRepository(_db).SaveAsync(held);
        var restored = Assert.Single(await new HeldBillRepository(new SqliteConnectionFactory(_file)).GetAllAsync());
        Assert.Equal(0.5m, restored.Cart.Lines[0].Quantity);
    }

    [Fact]
    public async Task Receipt_shows_gstin_and_the_tax_split_in_printable_characters()
    {
        var sale = await SellRiceAsync(0.350m);
        var config = new PosConfig { Gstin = "27ABCDE1234F1Z5" };
        var text = EscPosBuilder.BuildReceiptText(sale, config, sale.Items);
        Assert.Contains("GSTIN: 27ABCDE1234F1Z5", text);
        Assert.Contains("0.35 x 60.00", text);
        Assert.Contains("20.00", text); // taxable value of ₹21 at 5%
        Assert.True(text.All(char.IsAscii));
        Assert.True(text.Split('\n').All(line => line.TrimEnd('\r').Length <= 48));
    }

    private sealed class FakeServer(Func<HttpRequestMessage, HttpResponseMessage> reply) : HttpMessageHandler
    {
        public List<string> Paths { get; } = new();

        public static HttpResponseMessage Json(object body) => Raw(JsonSerializer.Serialize(body));

        public static HttpResponseMessage Raw(string json) =>
            new(HttpStatusCode.OK) { Content = new StringContent(json, Encoding.UTF8, "application/json") };

        protected override Task<HttpResponseMessage> SendAsync(HttpRequestMessage request, CancellationToken ct)
        {
            Paths.Add(request.RequestUri!.AbsolutePath);
            return Task.FromResult(reply(request));
        }
    }
}
