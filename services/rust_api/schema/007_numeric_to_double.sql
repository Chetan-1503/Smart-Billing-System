-- ============================================================================
-- S-Mart ERP — Convert NUMERIC money columns to DOUBLE PRECISION (007)
-- ============================================================================
-- The Rust backend models every money/rate field as f64, but the schema used
-- NUMERIC(12,2), which sqlx's strict type checker rejects at decode time
-- ("Rust type `f64` is not compatible with SQL type `NUMERIC`"). This migration
-- aligns the database with the code by converting all numeric columns to
-- DOUBLE PRECISION. Views are dropped/recreated because they depend on the
-- altered columns.
-- ============================================================================

DROP VIEW IF EXISTS v_daily_sales;
DROP VIEW IF EXISTS v_product_stock;

DO $$
DECLARE
    col record;
BEGIN
    FOR col IN
        SELECT table_schema, table_name, column_name
        FROM information_schema.columns
        WHERE data_type = 'numeric'
          AND table_schema = 'public'
    LOOP
        EXECUTE format(
            'ALTER TABLE %I.%I ALTER COLUMN %I TYPE DOUBLE PRECISION',
            col.table_schema, col.table_name, col.column_name
        );
    END LOOP;
END
$$;

-- Recreate the views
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