-- 010: Stock-count sessions (physical inventory audit with variance report).

CREATE TABLE IF NOT EXISTS stock_counts (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    store_id UUID REFERENCES stores(id),
    status TEXT NOT NULL DEFAULT 'OPEN',
    category_filter TEXT,
    notes TEXT,
    started_by UUID REFERENCES users(id),
    completed_by UUID REFERENCES users(id),
    started_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    completed_at TIMESTAMPTZ,
    CONSTRAINT chk_stock_counts_status CHECK (status IN ('OPEN', 'COMPLETED', 'CANCELLED'))
);

CREATE TABLE IF NOT EXISTS stock_count_items (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    count_id UUID NOT NULL REFERENCES stock_counts(id) ON DELETE CASCADE,
    product_id UUID NOT NULL REFERENCES products(id),
    expected_quantity INT NOT NULL,
    counted_quantity INT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT uq_stock_count_product UNIQUE (count_id, product_id),
    CONSTRAINT chk_counted_nonneg CHECK (counted_quantity IS NULL OR counted_quantity >= 0)
);

CREATE INDEX IF NOT EXISTS idx_stock_count_items_count ON stock_count_items(count_id);
CREATE INDEX IF NOT EXISTS idx_stock_counts_status ON stock_counts(status);

GRANT SELECT, INSERT, UPDATE, DELETE ON stock_counts TO smart_billing;
GRANT SELECT, INSERT, UPDATE, DELETE ON stock_count_items TO smart_billing;
