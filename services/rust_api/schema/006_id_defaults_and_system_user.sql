-- ============================================================================
-- S-Mart ERP — Fix id defaults + system user + selling_price backfill (006)
-- ============================================================================
-- The backend inserts rows into several tables WITHOUT an explicit id, relying
-- on a database default that migration 001 never set. This migration adds the
-- missing defaults and seeds a "system" user at the nil UUID so the sync engine
-- (which uses Uuid::nil() as cashier_id) satisfies the sales FK.
-- ============================================================================

ALTER TABLE products             ALTER COLUMN id SET DEFAULT gen_random_uuid();
ALTER TABLE customers            ALTER COLUMN id SET DEFAULT gen_random_uuid();
ALTER TABLE suppliers            ALTER COLUMN id SET DEFAULT gen_random_uuid();
ALTER TABLE users                ALTER COLUMN id SET DEFAULT gen_random_uuid();
ALTER TABLE payments             ALTER COLUMN id SET DEFAULT gen_random_uuid();
ALTER TABLE stock_adjustments    ALTER COLUMN id SET DEFAULT gen_random_uuid();
ALTER TABLE inventory_transactions ALTER COLUMN id SET DEFAULT gen_random_uuid();
ALTER TABLE audit_logs           ALTER COLUMN id SET DEFAULT gen_random_uuid();

-- Backfill selling_price from mrp where missing (POS bills on selling_price)
UPDATE products SET selling_price = COALESCE(selling_price, mrp)
WHERE selling_price IS NULL OR selling_price = 0;

-- System user at the nil UUID: the sync engine records sales with Uuid::nil()
-- as cashier_id, so this row must exist to satisfy the sales FK.
INSERT INTO users (id, username, password_hash, full_name, role, is_active)
VALUES (
    '00000000-0000-0000-0000-000000000000',
    'system',
    '$argon2id$v=19$m=19456,t=2,p=1$AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA$AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA',
    'System',
    'SYSTEM',
    TRUE
)
ON CONFLICT (id) DO NOTHING;