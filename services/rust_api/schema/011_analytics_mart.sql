-- 011: Analytics mart — fact table for the Python forecasting/BI service.

-- Grain: one row per sold line item. Always fresh (plain view).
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

-- Daily product movement (units + money per product per day).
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
