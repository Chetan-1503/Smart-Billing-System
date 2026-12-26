-- ============================================================================
-- S-Mart ERP — Integrity release (Migration 015)
--   * cost snapshot per sold line (profit no longer moves when cost changes)
--   * revocable refresh sessions
--   * payment method on customer collections (feeds the cash register)
--   * GST slabs in force since 22 September 2025
--   * reporting views that ignore cancelled bills and exclude GST from profit
-- Additive: no business data is dropped.
-- ============================================================================

-- 1. Cost snapshot ------------------------------------------------------------
ALTER TABLE sale_items ADD COLUMN IF NOT EXISTS unit_cost DOUBLE PRECISION;
UPDATE sale_items si SET unit_cost = p.cost_price
FROM products p WHERE p.sku = si.sku AND si.unit_cost IS NULL;

-- 2. Refresh sessions -----------------------------------------------------------
CREATE TABLE IF NOT EXISTS refresh_sessions (
    id UUID PRIMARY KEY,                       -- the refresh token's jti
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    expires_at TIMESTAMPTZ NOT NULL,
    revoked_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX IF NOT EXISTS idx_refresh_sessions_user ON refresh_sessions(user_id);

-- 3. How a customer paid off their balance --------------------------------------
ALTER TABLE customer_transactions ADD COLUMN IF NOT EXISTS payment_method TEXT;

-- 4. Returns look-ups -----------------------------------------------------------
CREATE INDEX IF NOT EXISTS idx_returns_original_sale ON returns(original_sale_id);
CREATE INDEX IF NOT EXISTS idx_inventory_transactions_reference
    ON inventory_transactions(reference_type, reference_id);

-- 5. Counters -------------------------------------------------------------------
INSERT INTO terminals (store_id, code, name, terminal_type)
SELECT s.id, t.code, t.name, t.kind
FROM (SELECT id FROM stores ORDER BY created_at LIMIT 1) s
CROSS JOIN (VALUES ('POS-01', 'Counter 1', 'POS'), ('WEB-01', 'Web counter', 'WEB')) AS t(code, name, kind)
ON CONFLICT (code) DO NOTHING;

-- 6. GST 2.0 slabs --------------------------------------------------------------
UPDATE taxes SET is_active = FALSE WHERE name IN ('GST 12%', 'GST 28%');
INSERT INTO taxes (name, cgst_rate, sgst_rate, igst_rate)
SELECT 'GST 40%', 20, 20, 40 WHERE NOT EXISTS (SELECT 1 FROM taxes WHERE name = 'GST 40%');

-- 7. Reporting views --------------------------------------------------------------
DROP VIEW IF EXISTS v_daily_product_sales;
DROP VIEW IF EXISTS v_fact_sales;
DROP VIEW IF EXISTS v_daily_sales;

CREATE VIEW v_daily_sales AS
SELECT
    DATE(created_at)     AS sale_date,
    COUNT(*)             AS total_bills,
    SUM(grand_total)     AS total_revenue,
    SUM(discount_amount) AS total_discounts,
    SUM(tax_amount)      AS total_tax,
    AVG(grand_total)     AS avg_bill_value
FROM sales
WHERE payment_status <> 'REFUNDED'
GROUP BY DATE(created_at);

-- One row per sold line. Prices include GST, so profit is measured on the
-- taxable value, against the cost captured when the line was sold.
CREATE VIEW v_fact_sales AS
SELECT
    s.id                AS sale_id,
    s.bill_no,
    DATE(s.created_at)  AS sale_date,
    s.created_at,
    si.id               AS sale_item_id,
    si.product_id,
    si.sku,
    si.product_name,
    c.name              AS category,
    b.name              AS brand,
    si.quantity,
    si.unit_price,
    si.discount_amount  AS line_discount,
    si.line_total,
    si.gst_rate,
    COALESCE(si.unit_cost, p.cost_price, 0)               AS unit_cost,
    si.quantity * COALESCE(si.unit_cost, p.cost_price, 0) AS line_cogs,
    si.line_total / (1 + si.gst_rate / 100)
        - si.quantity * COALESCE(si.unit_cost, p.cost_price, 0) AS line_profit
FROM sales s
JOIN sale_items si ON si.sale_id = s.id
LEFT JOIN products p ON p.sku = si.sku
LEFT JOIN categories c ON c.id = p.category_id
LEFT JOIN brands b ON b.id = p.brand_id
WHERE s.payment_status <> 'REFUNDED';

CREATE VIEW v_daily_product_sales AS
SELECT sale_date, product_id, sku, product_name, category,
       SUM(quantity) AS units_sold, SUM(line_total) AS revenue,
       SUM(line_cogs) AS cogs, SUM(line_profit) AS profit
FROM v_fact_sales
GROUP BY sale_date, product_id, sku, product_name, category;

-- ── Quantities are DOUBLE PRECISION (weighed goods); adding and subtracting
--    0.35 kg a few hundred times drifts to 92.99999999999986. Six decimals is
--    the finest precision a product can have, so round every stored value. ──
CREATE OR REPLACE FUNCTION round_product_stock() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    NEW.stock_quantity := ROUND(NEW.stock_quantity::numeric, 6)::float8;
    RETURN NEW;
END $$;

CREATE OR REPLACE FUNCTION round_batch_stock() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    NEW.quantity_on_hand := ROUND(NEW.quantity_on_hand::numeric, 6)::float8;
    RETURN NEW;
END $$;

CREATE OR REPLACE FUNCTION round_ledger_quantities() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    NEW.quantity_change := ROUND(NEW.quantity_change::numeric, 6)::float8;
    NEW.quantity_before := ROUND(NEW.quantity_before::numeric, 6)::float8;
    NEW.quantity_after := ROUND(NEW.quantity_after::numeric, 6)::float8;
    RETURN NEW;
END $$;

CREATE OR REPLACE TRIGGER trg_round_product_stock BEFORE INSERT OR UPDATE OF stock_quantity ON products
    FOR EACH ROW EXECUTE FUNCTION round_product_stock();
CREATE OR REPLACE TRIGGER trg_round_batch_stock BEFORE INSERT OR UPDATE OF quantity_on_hand ON inventory_batches
    FOR EACH ROW EXECUTE FUNCTION round_batch_stock();
CREATE OR REPLACE TRIGGER trg_round_ledger BEFORE INSERT ON inventory_transactions
    FOR EACH ROW EXECUTE FUNCTION round_ledger_quantities();

UPDATE products SET stock_quantity = stock_quantity;
UPDATE inventory_batches SET quantity_on_hand = quantity_on_hand;
