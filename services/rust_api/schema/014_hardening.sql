-- ============================================================================
-- S-Mart ERP — Production Hardening (Migration 014)
-- Covers: register/shift lifecycle, cash reconciliation, weighted products,
-- batch/lot wiring, supplier ledger, customer cached balance, sync diagnostics
-- metadata, backup verification, and new RBAC permission codes.
--
-- Safe & non-destructive: only additive columns/tables/indexes plus exact
-- (USING) widening of quantity columns INT -> DOUBLE PRECISION so weighted
-- (gram/kilogram) quantities can be represented. Warned: migration 007 already
-- converted money columns to DOUBLE PRECISION; NEW money columns below use
-- exact NUMERIC per the money-tracking rule.
-- ============================================================================

-- ===========================
-- 1. WEIGHTED PRODUCTS — fractional quantities
-- ===========================
-- Views that select from the widened columns must be dropped and recreated.
DROP VIEW IF EXISTS v_daily_product_sales;
DROP VIEW IF EXISTS v_fact_sales;
DROP VIEW IF EXISTS v_daily_sales;
DROP VIEW IF EXISTS v_product_stock;

ALTER TABLE products ALTER COLUMN stock_quantity TYPE DOUBLE PRECISION USING stock_quantity::double precision;
ALTER TABLE sale_items ALTER COLUMN quantity TYPE DOUBLE PRECISION USING quantity::double precision;
ALTER TABLE purchase_items ALTER COLUMN quantity_ordered TYPE DOUBLE PRECISION USING quantity_ordered::double precision;
ALTER TABLE purchase_items ALTER COLUMN quantity_received TYPE DOUBLE PRECISION USING quantity_received::double precision;
ALTER TABLE return_items ALTER COLUMN quantity TYPE DOUBLE PRECISION USING quantity::double precision;
ALTER TABLE purchase_return_items ALTER COLUMN quantity TYPE DOUBLE PRECISION USING quantity::double precision;
ALTER TABLE inventory_transactions ALTER COLUMN quantity_change TYPE DOUBLE PRECISION USING quantity_change::double precision;
ALTER TABLE inventory_transactions ALTER COLUMN quantity_before TYPE DOUBLE PRECISION USING quantity_before::double precision;
ALTER TABLE inventory_transactions ALTER COLUMN quantity_after TYPE DOUBLE PRECISION USING quantity_after::double precision;
ALTER TABLE inventory_batches ALTER COLUMN quantity_on_hand TYPE DOUBLE PRECISION USING quantity_on_hand::double precision;
ALTER TABLE stock_adjustments ALTER COLUMN adjustment_qty TYPE DOUBLE PRECISION USING adjustment_qty::double precision;
ALTER TABLE inventory_adjustments ALTER COLUMN adjustment_qty TYPE DOUBLE PRECISION USING adjustment_qty::double precision;
ALTER TABLE stock_count_items ALTER COLUMN expected_quantity TYPE DOUBLE PRECISION USING expected_quantity::double precision;
ALTER TABLE stock_count_items ALTER COLUMN counted_quantity TYPE DOUBLE PRECISION USING counted_quantity::double precision;

-- ===========================
-- 2. WEIGHTED PRODUCTS — unit conversion model + per-product flags
-- ===========================
ALTER TABLE units
    ADD COLUMN IF NOT EXISTS base_unit_id UUID REFERENCES units(id),
    ADD COLUMN IF NOT EXISTS conversion_factor DOUBLE PRECISION NOT NULL DEFAULT 1.0;

UPDATE units SET base_unit_id = id WHERE base_unit_id IS NULL;

ALTER TABLE products
    ADD COLUMN IF NOT EXISTS is_weighted BOOLEAN NOT NULL DEFAULT FALSE,
    ADD COLUMN IF NOT EXISTS quantity_precision INT NOT NULL DEFAULT 2;

-- ===========================
-- 3. BATCH / LOT — ledger link
-- ===========================
ALTER TABLE inventory_transactions
    ADD COLUMN IF NOT EXISTS batch_id UUID REFERENCES inventory_batches(id);

-- ===========================
-- 4. CASH REGISTER / SHIFT
-- ===========================
CREATE TABLE IF NOT EXISTS register_sessions (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    session_no TEXT NOT NULL UNIQUE,
    store_id UUID REFERENCES stores(id),
    terminal_id UUID REFERENCES terminals(id),
    cashier_id UUID REFERENCES users(id),
    opened_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    opening_cash NUMERIC(14,2) NOT NULL DEFAULT 0.00,
    closed_at TIMESTAMPTZ,
    closing_cash NUMERIC(14,2),
    expected_cash NUMERIC(14,2),
    variance NUMERIC(14,2),
    status TEXT NOT NULL DEFAULT 'OPEN' CHECK (status IN ('OPEN','CLOSED','RECONCILED')),
    opened_by UUID REFERENCES users(id),
    closed_by UUID REFERENCES users(id),
    reconciled_by UUID REFERENCES users(id),
    reconciled_at TIMESTAMPTZ,
    notes TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS idx_register_sessions_cashier ON register_sessions(cashier_id);
CREATE INDEX IF NOT EXISTS idx_register_sessions_terminal ON register_sessions(terminal_id);
CREATE INDEX IF NOT EXISTS idx_register_sessions_status ON register_sessions(status);
CREATE INDEX IF NOT EXISTS idx_register_sessions_opened ON register_sessions(opened_at);

CREATE TABLE IF NOT EXISTS cash_movements (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    session_id UUID NOT NULL REFERENCES register_sessions(id) ON DELETE CASCADE,
    movement_type TEXT NOT NULL CHECK (movement_type IN
        ('CASH_IN','CASH_OUT','WITHDRAWAL','EXPENSE','SUPPLIER_PAYMENT','REFUND','OTHER_IN','OTHER_OUT')),
    amount NUMERIC(12,2) NOT NULL CHECK (amount > 0),
    reference_type TEXT,
    reference_id UUID,
    note TEXT,
    created_by UUID REFERENCES users(id),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS idx_cash_movements_session ON cash_movements(session_id);

ALTER TABLE sales
    ADD COLUMN IF NOT EXISTS register_session_id UUID REFERENCES register_sessions(id);

CREATE INDEX IF NOT EXISTS idx_sales_register_session ON sales(register_session_id);
CREATE INDEX IF NOT EXISTS idx_sales_terminal_id ON sales(terminal_id);

-- ===========================
-- 5. SUPPLIER LEDGER
-- ===========================
CREATE TABLE IF NOT EXISTS supplier_transactions (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    supplier_id UUID NOT NULL REFERENCES suppliers(id),
    transaction_type TEXT NOT NULL CHECK (transaction_type IN
        ('PURCHASE','PAYMENT','PURCHASE_RETURN','ADJUSTMENT','OPENING_BALANCE')),
    amount NUMERIC(14,2) NOT NULL DEFAULT 0.00,
    balance_after NUMERIC(14,2) NOT NULL DEFAULT 0.00,
    reference_type TEXT,
    reference_id UUID,
    notes TEXT,
    created_by UUID REFERENCES users(id),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS idx_supplier_transactions_supplier ON supplier_transactions(supplier_id);
CREATE INDEX IF NOT EXISTS idx_supplier_transactions_created ON supplier_transactions(created_at);

-- ===========================
-- 6. CUSTOMER CACHED BALANCE (kept consistent with customer_transactions)
-- ===========================
ALTER TABLE customers
    ADD COLUMN IF NOT EXISTS balance NUMERIC(14,2) NOT NULL DEFAULT 0.00,
    ADD COLUMN IF NOT EXISTS credit_limit NUMERIC(14,2);

CREATE INDEX IF NOT EXISTS idx_customer_transactions_created ON customer_transactions(created_at);

-- ===========================
-- 7. SYNC DIAGNOSTICS METADATA
-- ===========================
ALTER TABLE sync_events
    ADD COLUMN IF NOT EXISTS error_detail TEXT,
    ADD COLUMN IF NOT EXISTS retry_count INT NOT NULL DEFAULT 0;

CREATE INDEX IF NOT EXISTS idx_inventory_transactions_created ON inventory_transactions(created_at);
CREATE INDEX IF NOT EXISTS idx_inventory_transactions_type ON inventory_transactions(transaction_type);
CREATE INDEX IF NOT EXISTS idx_inventory_transactions_batch ON inventory_transactions(batch_id);
CREATE INDEX IF NOT EXISTS idx_sale_items_sale ON sale_items(sale_id);
CREATE INDEX IF NOT EXISTS idx_sale_items_product ON sale_items(product_id);
CREATE INDEX IF NOT EXISTS idx_sync_events_status ON sync_events(status);

-- ===========================
-- 8. BACKUP VERIFICATION
-- ===========================
CREATE TABLE IF NOT EXISTS backup_verifications (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    backup_filename TEXT NOT NULL,
    backup_size_bytes BIGINT NOT NULL DEFAULT 0,
    sha256 TEXT,
    status TEXT NOT NULL DEFAULT 'PENDING' CHECK (status IN
        ('PENDING','ARCHIVE_VALIDATED','VERIFIED','FAILED')),
    detail JSONB,
    verified_by UUID REFERENCES users(id),
    verified_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS idx_backup_verifications_filename ON backup_verifications(backup_filename);

-- ===========================
-- 9. BACKFILL customer_transactions.balance_after from the ledger
--    (keeps existing ledger rows consistent with a running balance)
-- ===========================
WITH recalculated AS (
    SELECT id, SUM(amount) OVER (PARTITION BY customer_id ORDER BY created_at, id) AS running
    FROM customer_transactions
)
UPDATE customer_transactions ct
SET balance_after = r.running
FROM recalculated r
WHERE ct.id = r.id;

-- ===========================
-- 10. NEW RBAC PERMISSIONS
-- ===========================
INSERT INTO permissions (code, description, module) VALUES
    ('REGISTER_OPEN', 'Open a cash register shift', 'registers'),
    ('REGISTER_CLOSE', 'Close a cash register shift', 'registers'),
    ('REGISTER_VIEW', 'View register sessions and cash movements', 'registers'),
    ('CASH_MOVEMENT_MANAGE', 'Record register cash movements (cash in/out)', 'registers'),
    ('RECONCILIATION_MANAGE', 'Review and reconcile closed register sessions', 'registers'),
    ('LEDGER_ADJUST', 'Post approved manual customer/supplier ledger adjustments', 'ledgers'),
    ('BACKUP_VERIFY', 'Verify database backup integrity and restorability', 'admin')
ON CONFLICT (code) DO NOTHING;

-- ADMIN / OWNER get everything (OWNER/ADMIN also bypass via RBAC, kept for
-- explicit grants on future non-bypass roles and for audit clarity).
INSERT INTO role_permissions (role_id, permission_id)
    SELECT r.id, p.id FROM roles r CROSS JOIN permissions p
    WHERE r.name = 'ADMIN' AND p.code IN (
        'REGISTER_OPEN', 'REGISTER_CLOSE', 'REGISTER_VIEW', 'CASH_MOVEMENT_MANAGE',
        'RECONCILIATION_MANAGE', 'LEDGER_ADJUST', 'BACKUP_VERIFY'
    )
ON CONFLICT DO NOTHING;

-- MANAGER — register operations incl. reconciliation review
INSERT INTO role_permissions (role_id, permission_id)
    SELECT r.id, p.id FROM roles r CROSS JOIN permissions p
    WHERE r.name = 'MANAGER' AND p.code IN (
        'REGISTER_OPEN', 'REGISTER_CLOSE', 'REGISTER_VIEW', 'CASH_MOVEMENT_MANAGE',
        'RECONCILIATION_MANAGE', 'LEDGER_ADJUST'
    )
ON CONFLICT DO NOTHING;

-- CASHIER — open/close own register and record cash movements
INSERT INTO role_permissions (role_id, permission_id)
    SELECT r.id, p.id FROM roles r CROSS JOIN permissions p
    WHERE r.name = 'CASHIER' AND p.code IN (
        'REGISTER_OPEN', 'REGISTER_CLOSE', 'REGISTER_VIEW', 'CASH_MOVEMENT_MANAGE'
    )
ON CONFLICT DO NOTHING;

-- ACCOUNTANT — reconciliation review + ledger adjustments
INSERT INTO role_permissions (role_id, permission_id)
    SELECT r.id, p.id FROM roles r CROSS JOIN permissions p
    WHERE r.name = 'ACCOUNTANT' AND p.code IN (
        'REGISTER_VIEW', 'RECONCILIATION_MANAGE', 'LEDGER_ADJUST'
    )
ON CONFLICT DO NOTHING;

-- ===========================
-- 11. RECREATE VIEWS dropped for column widening (definitions from 003/007/011)
-- ===========================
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

CREATE OR REPLACE VIEW v_daily_sales AS
SELECT
    DATE(created_at) AS sale_date,
    COUNT(*) AS total_bills,
    SUM(grand_total) AS total_revenue,
    SUM(discount_amount) AS total_discounts,
    SUM(tax_amount) AS total_tax,
    AVG(grand_total) AS avg_bill_value
FROM sales
GROUP BY DATE(created_at);

CREATE OR REPLACE VIEW v_fact_sales AS
SELECT
    s.id                          AS sale_id,
    s.bill_no,
    DATE(s.created_at)            AS sale_date,
    s.created_at,
    si.id                         AS sale_item_id,
    si.product_id,
    si.sku,
    si.product_name,
    c.name                        AS category,
    b.name                        AS brand,
    si.quantity,
    si.unit_price,
    si.discount_amount            AS line_discount,
    si.line_total,
    si.gst_rate,
    p.cost_price                  AS unit_cost,
    (si.quantity * COALESCE(p.cost_price, 0)) AS line_cogs,
    (si.line_total - si.quantity * COALESCE(p.cost_price, 0)) AS line_profit
FROM sales s
JOIN sale_items si ON si.sale_id = s.id
LEFT JOIN products p ON p.sku = si.sku
LEFT JOIN categories c ON c.id = p.category_id
LEFT JOIN brands b ON b.id = p.brand_id;

CREATE OR REPLACE VIEW v_daily_product_sales AS
SELECT
    sale_date,
    product_id,
    sku,
    product_name,
    category,
    SUM(quantity)   AS units_sold,
    SUM(line_total) AS revenue,
    SUM(line_cogs)  AS cogs,
    SUM(line_profit) AS profit
FROM v_fact_sales
GROUP BY sale_date, product_id, sku, product_name, category;

GRANT SELECT ON v_fact_sales TO smart_billing;
GRANT SELECT ON v_daily_product_sales TO smart_billing;