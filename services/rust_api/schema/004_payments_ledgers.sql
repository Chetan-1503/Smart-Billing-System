-- ============================================================================
-- S-Mart ERP — Migration 004 (Payments, Stock Adjustments, Ledgers)
-- ============================================================================
-- Adds tables referenced by the plan's database structure that were not yet
-- present in migrations 001-003:
--   payments              (billing/payments modules)
--   stock_adjustments     (inventory module ledger)
--   customer_transactions (customer module ledger)
--   supplier_payments     (supplier module ledger)
-- ============================================================================

-- ===========================
-- 1. PAYMENTS
-- ===========================
-- A sale can have one or more payments (cash / UPI / card / mixed splits).
-- The critical billing transaction creates the payment record in the same
-- transaction as the sale, so we never get "payment recorded but stock not
-- reduced".

CREATE TABLE IF NOT EXISTS payments (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    sale_id UUID NOT NULL REFERENCES sales(id),
    payment_no TEXT NOT NULL UNIQUE,            -- e.g. 'PAY-20260816-001'
    payment_method TEXT NOT NULL,               -- CASH, UPI, CARD, CREDIT, MIXED
    amount NUMERIC(14, 2) NOT NULL,
    status TEXT NOT NULL DEFAULT 'PAID',        -- PAID, REFUNDED, FAILED
    reference TEXT,                             -- UPI ref, card txn id, etc.
    received_by UUID REFERENCES users(id),
    terminal_id UUID REFERENCES terminals(id),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS idx_payments_sale_id ON payments(sale_id);
CREATE INDEX IF NOT EXISTS idx_payments_method ON payments(payment_method);
CREATE INDEX IF NOT EXISTS idx_payments_created ON payments(created_at);

-- ===========================
-- 2. STOCK ADJUSTMENTS
-- ===========================
-- Manual stock corrections (damage, counting differences, write-offs).
-- Every adjustment also produces an inventory_transactions ledger row.

CREATE TABLE IF NOT EXISTS stock_adjustments (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    product_id UUID NOT NULL REFERENCES products(id),
    adjustment_qty INT NOT NULL,                -- positive = add, negative = remove
    reason TEXT NOT NULL,                       -- DAMAGE, COUNT_DIFFERENCE, WRITE_OFF, OTHER
    adjusted_by TEXT NOT NULL,
    terminal_id UUID REFERENCES terminals(id),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS idx_stock_adjustments_product ON stock_adjustments(product_id);
CREATE INDEX IF NOT EXISTS idx_stock_adjustments_created ON stock_adjustments(created_at);

-- ===========================
-- 3. CUSTOMER TRANSACTIONS (Ledger)
-- ===========================
-- Tracks every movement on a customer's account for traceability.

CREATE TABLE IF NOT EXISTS customer_transactions (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    customer_id UUID NOT NULL REFERENCES customers(id),
    transaction_type TEXT NOT NULL,             -- SALE, RETURN, PAYMENT, CREDIT_NOTE
    amount NUMERIC(14, 2) NOT NULL,
    balance_after NUMERIC(14, 2) NOT NULL DEFAULT 0.00,
    reference_type TEXT,                        -- SALE, RETURN, MANUAL
    reference_id UUID,
    notes TEXT,
    created_by UUID REFERENCES users(id),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS idx_customer_txn_customer ON customer_transactions(customer_id);
CREATE INDEX IF NOT EXISTS idx_customer_txn_created ON customer_transactions(created_at);

-- ===========================
-- 4. SUPPLIER PAYMENTS (Ledger)
-- ===========================
-- Tracks payments made to suppliers against purchases.

CREATE TABLE IF NOT EXISTS supplier_payments (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    supplier_id UUID NOT NULL REFERENCES suppliers(id),
    purchase_id UUID REFERENCES purchases(id),
    payment_no TEXT NOT NULL UNIQUE,            -- e.g. 'SUPPAY-20260816-001'
    amount NUMERIC(14, 2) NOT NULL,
    payment_method TEXT NOT NULL DEFAULT 'CASH', -- CASH, UPI, BANK_TRANSFER, CARD
    reference TEXT,
    recorded_by UUID REFERENCES users(id),
    paid_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS idx_supplier_payments_supplier ON supplier_payments(supplier_id);
CREATE INDEX IF NOT EXISTS idx_supplier_payments_purchase ON supplier_payments(purchase_id);
CREATE INDEX IF NOT EXISTS idx_supplier_payments_paid ON supplier_payments(paid_at);

-- ===========================
-- 5. UNIQUE CONSTRAINT FOR SYNC IDEMPOTENCY
-- ===========================
-- The sync engine deduplicates on sync_events.aggregate_id, but a hard unique
-- constraint guarantees the backend can never create duplicate sales even if
-- the POS resends a transaction.

DO $$
BEGIN
    IF NOT EXISTS (SELECT 1 FROM pg_constraint WHERE conname = 'uq_sync_events_aggregate') THEN
        ALTER TABLE sync_events ADD CONSTRAINT uq_sync_events_aggregate UNIQUE (aggregate_id);
    END IF;
END
$$;
