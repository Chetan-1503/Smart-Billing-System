namespace SMart.POS.LocalDatabase;

/// <summary>
/// SQLite schema for the local/offline safety layer.
/// Mirrors the archived POS schema plus sync queue and held bills.
/// </summary>
public static class SchemaStatements
{
    public static readonly string[] All =
    {
        Products,
        ProductBarcodes,
        Sales,
        SaleItems,
        SyncQueue,
        HeldBills,
        PosConfig,
        OfflineLogins,
    };

    /// <summary>Columns added after the first release, for counters already in use.</summary>
    public static readonly (string Table, string Column, string Definition)[] AddedColumns =
    {
        ("products", "is_weighted", "INTEGER NOT NULL DEFAULT 0"),
        ("products", "hsn_code", "TEXT NOT NULL DEFAULT ''"),
    };

    /// <summary>Events an older version gave up on are worth sending again.</summary>
    public const string RetryAbandonedEvents = "UPDATE sync_queue SET status = 'PENDING' WHERE status = 'FAILED'";

    public const string OfflineLogins = """
        CREATE TABLE IF NOT EXISTS offline_logins (
            username TEXT PRIMARY KEY,
            user_id TEXT NOT NULL,
            role TEXT NOT NULL,
            password_hash TEXT NOT NULL,
            verified_at TEXT NOT NULL
        );
        """;

    public const string Products = """
        CREATE TABLE IF NOT EXISTS products (
            id TEXT PRIMARY KEY,
            sku TEXT NOT NULL UNIQUE,
            barcode TEXT NOT NULL,
            name TEXT NOT NULL,
            mrp REAL NOT NULL DEFAULT 0,
            cost_price REAL NOT NULL DEFAULT 0,
            selling_price REAL NOT NULL DEFAULT 0,
            gst_rate REAL NOT NULL DEFAULT 18.0,
            stock_quantity INTEGER NOT NULL DEFAULT 0,
            is_active INTEGER NOT NULL DEFAULT 1,
            is_weighted INTEGER NOT NULL DEFAULT 0,
            hsn_code TEXT NOT NULL DEFAULT ''
        );
        """;

    public const string ProductBarcodes = """
        CREATE TABLE IF NOT EXISTS product_barcodes (
            id TEXT PRIMARY KEY,
            product_id TEXT NOT NULL,
            barcode TEXT NOT NULL UNIQUE,
            barcode_type TEXT NOT NULL DEFAULT 'EAN13',
            is_primary INTEGER NOT NULL DEFAULT 0
        );
        CREATE INDEX IF NOT EXISTS idx_product_barcodes_barcode ON product_barcodes(barcode);
        """;

    public const string Sales = """
        CREATE TABLE IF NOT EXISTS sales (
            id TEXT PRIMARY KEY,
            bill_no TEXT NOT NULL UNIQUE,
            counter_id TEXT NOT NULL,
            cashier_id TEXT NOT NULL,
            customer_name TEXT,
            customer_phone TEXT,
            subtotal REAL NOT NULL DEFAULT 0,
            taxable_amount REAL NOT NULL DEFAULT 0,
            cgst_amount REAL NOT NULL DEFAULT 0,
            sgst_amount REAL NOT NULL DEFAULT 0,
            discount_amount REAL NOT NULL DEFAULT 0,
            grand_total REAL NOT NULL DEFAULT 0,
            payment_split_json TEXT NOT NULL DEFAULT '{}',
            created_at TEXT NOT NULL,
            status TEXT NOT NULL DEFAULT 'PENDING_SYNC'
        );
        """;

    public const string SaleItems = """
        CREATE TABLE IF NOT EXISTS sale_items (
            id TEXT PRIMARY KEY,
            sale_id TEXT NOT NULL,
            sku TEXT NOT NULL,
            product_name TEXT NOT NULL,
            quantity INTEGER NOT NULL,
            unit_price REAL NOT NULL,
            discount_amount REAL NOT NULL DEFAULT 0,
            gst_rate REAL NOT NULL DEFAULT 18.0,
            taxable_amount REAL NOT NULL DEFAULT 0,
            cgst_amount REAL NOT NULL DEFAULT 0,
            sgst_amount REAL NOT NULL DEFAULT 0,
            line_total REAL NOT NULL DEFAULT 0
        );
        CREATE INDEX IF NOT EXISTS idx_sale_items_sale ON sale_items(sale_id);
        """;

    public const string SyncQueue = """
        CREATE TABLE IF NOT EXISTS sync_queue (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            event_id TEXT NOT NULL UNIQUE,
            device_id TEXT NOT NULL,
            event_type TEXT NOT NULL,
            payload TEXT NOT NULL,
            status TEXT NOT NULL DEFAULT 'PENDING',
            occurred_at TEXT NOT NULL,
            created_at TEXT NOT NULL,
            synced_at TEXT,
            last_error TEXT,
            retry_count INTEGER NOT NULL DEFAULT 0
        );
        CREATE INDEX IF NOT EXISTS idx_sync_queue_status ON sync_queue(status, created_at);
        """;

    public const string HeldBills = """
        CREATE TABLE IF NOT EXISTS held_bills (
            id TEXT PRIMARY KEY,
            reference_name TEXT NOT NULL,
            cart_json TEXT NOT NULL,
            created_at TEXT NOT NULL
        );
        """;

    public const string PosConfig = """
        CREATE TABLE IF NOT EXISTS pos_config (
            key TEXT PRIMARY KEY,
            value TEXT NOT NULL
        );
        """;
}
