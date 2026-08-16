-- ============================================================================
-- S-Mart ERP — Full PostgreSQL Schema (Migration 003)
-- ============================================================================
-- This migration expands the database to support the complete S-Mart
-- architecture: RBAC, multi-barcode products, inventory ledger, purchases,
-- returns, suppliers, customers, stores, terminals, and audit logging.
-- ============================================================================

-- ===========================
-- 1. STORES & TERMINALS
-- ===========================

CREATE TABLE IF NOT EXISTS stores (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    code TEXT NOT NULL UNIQUE,              -- e.g. 'STORE-01'
    name TEXT NOT NULL,                     -- e.g. 'S-Mart Main Branch'
    address TEXT,
    city TEXT,
    state TEXT,
    pincode TEXT,
    phone TEXT,
    email TEXT,
    gstin TEXT,                             -- Store-level GSTIN
    is_active BOOLEAN NOT NULL DEFAULT TRUE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE IF NOT EXISTS terminals (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    store_id UUID NOT NULL REFERENCES stores(id),
    code TEXT NOT NULL UNIQUE,              -- e.g. 'POS01', 'POS02'
    name TEXT NOT NULL,                     -- e.g. 'Counter 1'
    terminal_type TEXT NOT NULL DEFAULT 'POS', -- POS, MOBILE, WEB
    is_active BOOLEAN NOT NULL DEFAULT TRUE,
    last_seen_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- ===========================
-- 2. IDENTITY & ACCESS (RBAC)
-- ===========================

CREATE TABLE IF NOT EXISTS roles (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    name TEXT NOT NULL UNIQUE,              -- OWNER, ADMIN, MANAGER, CASHIER, INVENTORY_MANAGER, ACCOUNTANT
    description TEXT,
    is_system_role BOOLEAN NOT NULL DEFAULT FALSE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE IF NOT EXISTS permissions (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    code TEXT NOT NULL UNIQUE,              -- e.g. 'BILL_CREATE', 'BILL_CANCEL', 'PRICE_CHANGE'
    description TEXT,
    module TEXT NOT NULL,                   -- e.g. 'billing', 'inventory', 'users'
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE IF NOT EXISTS role_permissions (
    role_id UUID NOT NULL REFERENCES roles(id) ON DELETE CASCADE,
    permission_id UUID NOT NULL REFERENCES permissions(id) ON DELETE CASCADE,
    PRIMARY KEY (role_id, permission_id)
);

-- Seed default roles
INSERT INTO roles (name, description, is_system_role) VALUES
    ('OWNER', 'Store owner with full access', TRUE),
    ('ADMIN', 'Administrator with near-full access', TRUE),
    ('MANAGER', 'Store manager', TRUE),
    ('CASHIER', 'Billing counter operator', TRUE),
    ('INVENTORY_MANAGER', 'Inventory and stock operations', TRUE),
    ('ACCOUNTANT', 'Financial reports and expenses', TRUE)
ON CONFLICT (name) DO NOTHING;

-- Seed default permissions
INSERT INTO permissions (code, description, module) VALUES
    ('BILL_CREATE', 'Create new bills', 'billing'),
    ('BILL_CANCEL', 'Cancel existing bills', 'billing'),
    ('BILL_VIEW', 'View bills and invoices', 'billing'),
    ('PRICE_CHANGE', 'Change product prices', 'products'),
    ('PRODUCT_CREATE', 'Create new products', 'products'),
    ('PRODUCT_EDIT', 'Edit product details', 'products'),
    ('PRODUCT_DELETE', 'Delete/deactivate products', 'products'),
    ('STOCK_VIEW', 'View stock levels', 'inventory'),
    ('STOCK_ADJUST', 'Adjust stock quantities', 'inventory'),
    ('PURCHASE_CREATE', 'Create purchase orders', 'purchases'),
    ('PURCHASE_RECEIVE', 'Receive purchase goods', 'purchases'),
    ('RETURN_CREATE', 'Process returns', 'returns'),
    ('SUPPLIER_MANAGE', 'Manage suppliers', 'suppliers'),
    ('CUSTOMER_MANAGE', 'Manage customers', 'customers'),
    ('EXPENSE_MANAGE', 'Manage expenses', 'expenses'),
    ('REPORT_VIEW', 'View reports', 'reports'),
    ('REPORT_PROFIT', 'View profit reports', 'reports'),
    ('USER_MANAGE', 'Manage users', 'users'),
    ('SETTINGS_MANAGE', 'Manage system settings', 'settings'),
    ('AUDIT_VIEW', 'View audit logs', 'audit'),
    ('DISCOUNT_APPLY', 'Apply discounts on bills', 'billing'),
    ('DISCOUNT_MANAGE', 'Manage discount rules', 'billing')
ON CONFLICT (code) DO NOTHING;

-- Assign permissions to roles (OWNER gets all, CASHIER gets billing only, etc.)
-- OWNER: all permissions
INSERT INTO role_permissions (role_id, permission_id)
    SELECT r.id, p.id FROM roles r CROSS JOIN permissions p WHERE r.name = 'OWNER'
ON CONFLICT DO NOTHING;

-- ADMIN: all except USER_MANAGE and SETTINGS_MANAGE
INSERT INTO role_permissions (role_id, permission_id)
    SELECT r.id, p.id FROM roles r CROSS JOIN permissions p
    WHERE r.name = 'ADMIN' AND p.code NOT IN ('USER_MANAGE', 'SETTINGS_MANAGE')
ON CONFLICT DO NOTHING;

-- MANAGER: billing, products, inventory, purchases, returns, suppliers, customers, reports
INSERT INTO role_permissions (role_id, permission_id)
    SELECT r.id, p.id FROM roles r CROSS JOIN permissions p
    WHERE r.name = 'MANAGER' AND p.code IN (
        'BILL_CREATE', 'BILL_CANCEL', 'BILL_VIEW',
        'PRICE_CHANGE', 'PRODUCT_CREATE', 'PRODUCT_EDIT',
        'STOCK_VIEW', 'STOCK_ADJUST',
        'PURCHASE_CREATE', 'PURCHASE_RECEIVE',
        'RETURN_CREATE',
        'SUPPLIER_MANAGE', 'CUSTOMER_MANAGE',
        'REPORT_VIEW', 'REPORT_PROFIT',
        'DISCOUNT_APPLY', 'DISCOUNT_MANAGE'
    )
ON CONFLICT DO NOTHING;

-- CASHIER: billing only
INSERT INTO role_permissions (role_id, permission_id)
    SELECT r.id, p.id FROM roles r CROSS JOIN permissions p
    WHERE r.name = 'CASHIER' AND p.code IN (
        'BILL_CREATE', 'BILL_VIEW', 'DISCOUNT_APPLY', 'STOCK_VIEW'
    )
ON CONFLICT DO NOTHING;

-- INVENTORY_MANAGER: inventory + products + purchases
INSERT INTO role_permissions (role_id, permission_id)
    SELECT r.id, p.id FROM roles r CROSS JOIN permissions p
    WHERE r.name = 'INVENTORY_MANAGER' AND p.code IN (
        'STOCK_VIEW', 'STOCK_ADJUST',
        'PRODUCT_CREATE', 'PRODUCT_EDIT',
        'PURCHASE_CREATE', 'PURCHASE_RECEIVE',
        'SUPPLIER_MANAGE', 'RETURN_CREATE'
    )
ON CONFLICT DO NOTHING;

-- ACCOUNTANT: reports + expenses
INSERT INTO role_permissions (role_id, permission_id)
    SELECT r.id, p.id FROM roles r CROSS JOIN permissions p
    WHERE r.name = 'ACCOUNTANT' AND p.code IN (
        'BILL_VIEW', 'REPORT_VIEW', 'REPORT_PROFIT',
        'EXPENSE_MANAGE', 'STOCK_VIEW'
    )
ON CONFLICT DO NOTHING;

-- Expand users table
ALTER TABLE users ADD COLUMN IF NOT EXISTS full_name TEXT;
ALTER TABLE users ADD COLUMN IF NOT EXISTS email TEXT;
ALTER TABLE users ADD COLUMN IF NOT EXISTS phone TEXT;
ALTER TABLE users ADD COLUMN IF NOT EXISTS role_id UUID REFERENCES roles(id);
ALTER TABLE users ADD COLUMN IF NOT EXISTS store_id UUID REFERENCES stores(id);
ALTER TABLE users ADD COLUMN IF NOT EXISTS is_active BOOLEAN NOT NULL DEFAULT TRUE;
ALTER TABLE users ADD COLUMN IF NOT EXISTS updated_at TIMESTAMPTZ NOT NULL DEFAULT now();

-- ===========================
-- 3. PRODUCT CATALOG
-- ===========================

CREATE TABLE IF NOT EXISTS categories (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    name TEXT NOT NULL UNIQUE,
    parent_id UUID REFERENCES categories(id), -- hierarchical categories
    description TEXT,
    is_active BOOLEAN NOT NULL DEFAULT TRUE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE IF NOT EXISTS brands (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    name TEXT NOT NULL UNIQUE,
    description TEXT,
    is_active BOOLEAN NOT NULL DEFAULT TRUE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE IF NOT EXISTS units (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    name TEXT NOT NULL UNIQUE,              -- e.g. 'Pieces', 'Kilograms', 'Litres'
    abbreviation TEXT NOT NULL UNIQUE,      -- e.g. 'pcs', 'kg', 'L'
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- Seed common units
INSERT INTO units (name, abbreviation) VALUES
    ('Pieces', 'pcs'),
    ('Kilograms', 'kg'),
    ('Grams', 'g'),
    ('Litres', 'L'),
    ('Millilitres', 'ml'),
    ('Metres', 'm'),
    ('Box', 'box'),
    ('Pack', 'pack'),
    ('Dozen', 'doz'),
    ('Pair', 'pair')
ON CONFLICT (name) DO NOTHING;

-- Expand products table with new columns
ALTER TABLE products ADD COLUMN IF NOT EXISTS category_id UUID REFERENCES categories(id);
ALTER TABLE products ADD COLUMN IF NOT EXISTS brand_id UUID REFERENCES brands(id);
ALTER TABLE products ADD COLUMN IF NOT EXISTS unit_id UUID REFERENCES units(id);
ALTER TABLE products ADD COLUMN IF NOT EXISTS hsn_code TEXT;                -- HSN code for GST
ALTER TABLE products ADD COLUMN IF NOT EXISTS selling_price NUMERIC(12, 2);
ALTER TABLE products ADD COLUMN IF NOT EXISTS purchase_price NUMERIC(12, 2);
ALTER TABLE products ADD COLUMN IF NOT EXISTS min_stock_level INT NOT NULL DEFAULT 0;
ALTER TABLE products ADD COLUMN IF NOT EXISTS description TEXT;
ALTER TABLE products ADD COLUMN IF NOT EXISTS updated_at TIMESTAMPTZ NOT NULL DEFAULT now();

-- Multiple barcodes per product
CREATE TABLE IF NOT EXISTS product_barcodes (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    product_id UUID NOT NULL REFERENCES products(id) ON DELETE CASCADE,
    barcode TEXT NOT NULL UNIQUE,
    barcode_type TEXT NOT NULL DEFAULT 'EAN13', -- EAN13, EAN8, UPC, CODE128, CODE39, QR
    is_primary BOOLEAN NOT NULL DEFAULT FALSE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS idx_product_barcodes_barcode ON product_barcodes(barcode);
CREATE INDEX IF NOT EXISTS idx_product_barcodes_product_id ON product_barcodes(product_id);

-- ===========================
-- 4. SUPPLIERS
-- ===========================

CREATE TABLE IF NOT EXISTS suppliers (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    code TEXT NOT NULL UNIQUE,              -- e.g. 'SUP-001'
    name TEXT NOT NULL,
    contact_person TEXT,
    phone TEXT,
    email TEXT,
    address TEXT,
    city TEXT,
    state TEXT,
    pincode TEXT,
    gstin TEXT,
    payment_terms TEXT,                     -- e.g. 'Net 30', 'COD'
    outstanding_amount NUMERIC(14, 2) NOT NULL DEFAULT 0.00,
    is_active BOOLEAN NOT NULL DEFAULT TRUE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- Link products to their default supplier
ALTER TABLE products ADD COLUMN IF NOT EXISTS supplier_id UUID REFERENCES suppliers(id);

-- ===========================
-- 5. CUSTOMERS
-- ===========================

CREATE TABLE IF NOT EXISTS customers (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    code TEXT UNIQUE,                       -- optional customer code
    name TEXT NOT NULL,
    phone TEXT,
    email TEXT,
    address TEXT,
    city TEXT,
    gstin TEXT,                             -- for B2B customers
    loyalty_points INT NOT NULL DEFAULT 0,
    total_purchases NUMERIC(14, 2) NOT NULL DEFAULT 0.00,
    is_active BOOLEAN NOT NULL DEFAULT TRUE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS idx_customers_phone ON customers(phone);

-- ===========================
-- 6. TAXES & DISCOUNTS
-- ===========================

CREATE TABLE IF NOT EXISTS taxes (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    name TEXT NOT NULL,                     -- e.g. 'GST 5%', 'GST 12%', 'GST 18%', 'GST 28%'
    hsn_code TEXT,
    cgst_rate NUMERIC(5, 2) NOT NULL,       -- Central GST rate
    sgst_rate NUMERIC(5, 2) NOT NULL,       -- State GST rate
    igst_rate NUMERIC(5, 2) NOT NULL DEFAULT 0.00, -- Interstate GST rate
    cess_rate NUMERIC(5, 2) NOT NULL DEFAULT 0.00,
    is_active BOOLEAN NOT NULL DEFAULT TRUE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- Seed common GST rates
INSERT INTO taxes (name, cgst_rate, sgst_rate, igst_rate) VALUES
    ('GST 0%', 0.00, 0.00, 0.00),
    ('GST 5%', 2.50, 2.50, 5.00),
    ('GST 12%', 6.00, 6.00, 12.00),
    ('GST 18%', 9.00, 9.00, 18.00),
    ('GST 28%', 14.00, 14.00, 28.00)
ON CONFLICT DO NOTHING;

CREATE TABLE IF NOT EXISTS discounts (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    name TEXT NOT NULL,                     -- e.g. 'Festive Sale 10%', 'Loyalty Discount'
    discount_type TEXT NOT NULL,            -- PERCENTAGE, FLAT_AMOUNT
    value NUMERIC(12, 2) NOT NULL,          -- 10.00 for 10% or ₹10 flat
    min_bill_amount NUMERIC(12, 2),         -- minimum bill for discount to apply
    max_discount_amount NUMERIC(12, 2),     -- cap on discount
    applicable_to TEXT NOT NULL DEFAULT 'ALL', -- ALL, CATEGORY, PRODUCT, CUSTOMER
    applicable_id UUID,                     -- FK to category/product/customer if specific
    valid_from TIMESTAMPTZ,
    valid_until TIMESTAMPTZ,
    is_active BOOLEAN NOT NULL DEFAULT TRUE,
    created_by UUID REFERENCES users(id),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- ===========================
-- 7. SALES (Expand existing)
-- ===========================

ALTER TABLE sales ADD COLUMN IF NOT EXISTS terminal_id UUID REFERENCES terminals(id);
ALTER TABLE sales ADD COLUMN IF NOT EXISTS customer_id UUID REFERENCES customers(id);
ALTER TABLE sales ADD COLUMN IF NOT EXISTS payment_status TEXT NOT NULL DEFAULT 'PAID';   -- PAID, PARTIAL, CREDIT, REFUNDED
ALTER TABLE sales ADD COLUMN IF NOT EXISTS return_status TEXT NOT NULL DEFAULT 'NONE';    -- NONE, PARTIAL, FULL
ALTER TABLE sales ADD COLUMN IF NOT EXISTS notes TEXT;
ALTER TABLE sales ADD COLUMN IF NOT EXISTS updated_at TIMESTAMPTZ NOT NULL DEFAULT now();

CREATE INDEX IF NOT EXISTS idx_sales_created_at ON sales(created_at);
CREATE INDEX IF NOT EXISTS idx_sales_bill_no ON sales(bill_no);
CREATE INDEX IF NOT EXISTS idx_sales_customer_id ON sales(customer_id);

-- ===========================
-- 8. INVENTORY LEDGER
-- ===========================
-- Instead of just stock_quantity ± 1, maintain a full ledger

CREATE TABLE IF NOT EXISTS inventory_transactions (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    product_id UUID NOT NULL REFERENCES products(id),
    transaction_type TEXT NOT NULL,         -- OPENING, PURCHASE, SALE, RETURN, DAMAGE, ADJUSTMENT, TRANSFER
    reference_type TEXT,                    -- SALE, PURCHASE, RETURN, MANUAL
    reference_id UUID,                      -- FK to sale/purchase/return id
    quantity_change INT NOT NULL,            -- positive = in, negative = out
    quantity_before INT NOT NULL,
    quantity_after INT NOT NULL,
    unit_cost NUMERIC(12, 2),
    notes TEXT,
    performed_by UUID REFERENCES users(id),
    terminal_id UUID REFERENCES terminals(id),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS idx_inventory_txn_product ON inventory_transactions(product_id);
CREATE INDEX IF NOT EXISTS idx_inventory_txn_type ON inventory_transactions(transaction_type);
CREATE INDEX IF NOT EXISTS idx_inventory_txn_created ON inventory_transactions(created_at);

-- ===========================
-- 9. PURCHASES
-- ===========================

CREATE TABLE IF NOT EXISTS purchases (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    purchase_no TEXT NOT NULL UNIQUE,        -- e.g. 'PO-20260816-001'
    supplier_id UUID NOT NULL REFERENCES suppliers(id),
    store_id UUID NOT NULL REFERENCES stores(id),
    status TEXT NOT NULL DEFAULT 'ORDERED',   -- ORDERED, RECEIVED, PARTIAL, CANCELLED
    order_date TIMESTAMPTZ NOT NULL DEFAULT now(),
    expected_date DATE,
    received_date TIMESTAMPTZ,
    subtotal NUMERIC(14, 2) NOT NULL DEFAULT 0.00,
    tax_amount NUMERIC(14, 2) NOT NULL DEFAULT 0.00,
    discount_amount NUMERIC(14, 2) NOT NULL DEFAULT 0.00,
    grand_total NUMERIC(14, 2) NOT NULL DEFAULT 0.00,
    payment_status TEXT NOT NULL DEFAULT 'PENDING', -- PENDING, PAID, PARTIAL
    notes TEXT,
    created_by UUID REFERENCES users(id),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE IF NOT EXISTS purchase_items (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    purchase_id UUID NOT NULL REFERENCES purchases(id) ON DELETE CASCADE,
    product_id UUID NOT NULL REFERENCES products(id),
    quantity_ordered INT NOT NULL,
    quantity_received INT NOT NULL DEFAULT 0,
    unit_cost NUMERIC(12, 2) NOT NULL,
    tax_amount NUMERIC(12, 2) NOT NULL DEFAULT 0.00,
    line_total NUMERIC(12, 2) NOT NULL,
    batch_no TEXT,
    expiry_date DATE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- ===========================
-- 10. RETURNS
-- ===========================

CREATE TABLE IF NOT EXISTS returns (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    return_no TEXT NOT NULL UNIQUE,          -- e.g. 'RET-20260816-001'
    original_sale_id UUID NOT NULL REFERENCES sales(id), -- never delete original sale
    customer_id UUID REFERENCES customers(id),
    store_id UUID REFERENCES stores(id),
    terminal_id UUID REFERENCES terminals(id),
    return_type TEXT NOT NULL DEFAULT 'REFUND', -- REFUND, EXCHANGE, CREDIT
    subtotal NUMERIC(12, 2) NOT NULL DEFAULT 0.00,
    tax_refund NUMERIC(12, 2) NOT NULL DEFAULT 0.00,
    grand_total NUMERIC(12, 2) NOT NULL DEFAULT 0.00,
    refund_method TEXT,                     -- CASH, UPI, CARD, CREDIT_NOTE
    reason TEXT,
    processed_by UUID REFERENCES users(id),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE IF NOT EXISTS return_items (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    return_id UUID NOT NULL REFERENCES returns(id) ON DELETE CASCADE,
    product_id UUID NOT NULL REFERENCES products(id),
    original_sale_item_id UUID REFERENCES sale_items(id),
    quantity INT NOT NULL,
    unit_price NUMERIC(12, 2) NOT NULL,
    line_total NUMERIC(12, 2) NOT NULL,
    reason TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- ===========================
-- 11. EXPENSES
-- ===========================

CREATE TABLE IF NOT EXISTS expenses (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    store_id UUID REFERENCES stores(id),
    category TEXT NOT NULL,                 -- RENT, SALARY, UTILITIES, MAINTENANCE, OTHER
    description TEXT NOT NULL,
    amount NUMERIC(14, 2) NOT NULL,
    expense_date DATE NOT NULL DEFAULT CURRENT_DATE,
    payment_method TEXT,                    -- CASH, UPI, BANK_TRANSFER
    receipt_reference TEXT,
    recorded_by UUID REFERENCES users(id),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- ===========================
-- 12. AUDIT LOGS
-- ===========================

CREATE TABLE IF NOT EXISTS audit_logs (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id UUID REFERENCES users(id),
    username TEXT,                           -- denormalized for quick lookup
    action TEXT NOT NULL,                   -- e.g. 'PRICE_CHANGED', 'STOCK_ADJUSTED', 'USER_CREATED'
    entity_type TEXT NOT NULL,              -- e.g. 'product', 'user', 'sale', 'inventory'
    entity_id UUID,
    old_value JSONB,                        -- state before change
    new_value JSONB,                        -- state after change
    terminal_id UUID REFERENCES terminals(id),
    ip_address TEXT,
    device_info TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS idx_audit_logs_user ON audit_logs(user_id);
CREATE INDEX IF NOT EXISTS idx_audit_logs_action ON audit_logs(action);
CREATE INDEX IF NOT EXISTS idx_audit_logs_entity ON audit_logs(entity_type, entity_id);
CREATE INDEX IF NOT EXISTS idx_audit_logs_created ON audit_logs(created_at);

-- ===========================
-- 13. SYNC LOGS (expand existing)
-- ===========================

CREATE TABLE IF NOT EXISTS sync_logs (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    terminal_id UUID REFERENCES terminals(id),
    device_id TEXT NOT NULL,
    sync_direction TEXT NOT NULL DEFAULT 'UP', -- UP (device→server), DOWN (server→device)
    events_count INT NOT NULL DEFAULT 0,
    events_processed INT NOT NULL DEFAULT 0,
    events_failed INT NOT NULL DEFAULT 0,
    started_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    completed_at TIMESTAMPTZ,
    status TEXT NOT NULL DEFAULT 'IN_PROGRESS', -- IN_PROGRESS, COMPLETED, FAILED
    error_message TEXT
);

-- ===========================
-- 14. USEFUL VIEWS
-- ===========================

-- Product stock summary with low-stock flag
CREATE OR REPLACE VIEW v_product_stock AS
SELECT
    p.id,
    p.sku,
    p.name,
    c.name AS category,
    b.name AS brand,
    p.mrp,
    p.selling_price,
    p.stock_quantity,
    p.min_stock_level,
    CASE
        WHEN p.stock_quantity <= 0 THEN 'OUT_OF_STOCK'
        WHEN p.stock_quantity <= p.min_stock_level THEN 'LOW_STOCK'
        ELSE 'IN_STOCK'
    END AS stock_status,
    p.is_active
FROM products p
LEFT JOIN categories c ON p.category_id = c.id
LEFT JOIN brands b ON p.brand_id = b.id
WHERE p.is_active = TRUE;

-- Daily sales summary
CREATE OR REPLACE VIEW v_daily_sales AS
SELECT
    DATE(created_at) AS sale_date,
    COUNT(*) AS total_bills,
    SUM(grand_total) AS total_revenue,
    SUM(discount_amount) AS total_discounts,
    SUM(tax_amount) AS total_tax,
    AVG(grand_total) AS avg_bill_value
FROM sales
GROUP BY DATE(created_at)
ORDER BY sale_date DESC;
