-- 008_rbac_enforcement.sql
-- Phase 1 (Foundation) of the billing-system blueprint:
--   * per-user permission overrides
--   * normalize inconsistent role strings on users.role
--   * backfill users.role_id from roles.name
--   * add read-oriented permissions required by the API route map
--   * grant them to the default role matrix

BEGIN;

CREATE TABLE IF NOT EXISTS user_permissions (
    user_id       UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    permission_id UUID NOT NULL REFERENCES permissions(id) ON DELETE CASCADE,
    granted       BOOLEAN NOT NULL DEFAULT TRUE,   -- TRUE = grant override, FALSE = deny override
    created_at    TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (user_id, permission_id)
);

CREATE INDEX IF NOT EXISTS idx_user_permissions_user ON user_permissions(user_id);

-- Normalize free-text roles written before RBAC landed.
UPDATE users SET role = 'ADMIN'    WHERE lower(role) = 'admin';
UPDATE users SET role = 'OWNER'    WHERE lower(role) = 'owner';
UPDATE users SET role = 'MANAGER'  WHERE lower(role) = 'manager';
UPDATE users SET role = 'CASHIER'  WHERE lower(role) = 'cashier';
UPDATE users SET role = 'ACCOUNTANT' WHERE lower(role) = 'accountant';
UPDATE users SET role = 'INVENTORY_MANAGER' WHERE role IN ('INVENTORYSTAFF', 'inventory_manager');

-- Backfill role_id where possible.
UPDATE users u
SET role_id = r.id
FROM roles r
WHERE u.role_id IS NULL AND upper(r.name) = upper(u.role);

-- Read permissions that were missing from the original catalog.
INSERT INTO permissions (code, description, module) VALUES
    ('PRODUCT_VIEW',  'View product catalog / barcode lookup', 'products'),
    ('PURCHASE_VIEW', 'View purchase orders',               'purchases'),
    ('PAYMENT_VIEW',  'View payments',                      'payments'),
    ('SYNC_DEVICE',   'Push/pull offline POS sync data',    'sync')
ON CONFLICT (code) DO NOTHING;

-- OWNER/ADMIN already get everything via CROSS JOIN below; refresh their grants
-- so newly inserted codes are included too.
INSERT INTO role_permissions (role_id, permission_id)
    SELECT r.id, p.id FROM roles r CROSS JOIN permissions p WHERE r.name IN ('OWNER')
ON CONFLICT DO NOTHING;

INSERT INTO role_permissions (role_id, permission_id)
    SELECT r.id, p.id FROM roles r CROSS JOIN permissions p
    WHERE r.name = 'ADMIN'
ON CONFLICT DO NOTHING;

-- MANAGER: full module access minus user/settings management.
INSERT INTO role_permissions (role_id, permission_id)
    SELECT r.id, p.id FROM roles r CROSS JOIN permissions p
    WHERE r.name = 'MANAGER' AND p.code NOT IN ('USER_MANAGE', 'SETTINGS_MANAGE')
ON CONFLICT DO NOTHING;

-- CASHIER: billing + catalog reads + device sync.
INSERT INTO role_permissions (role_id, permission_id)
    SELECT r.id, p.id FROM roles r CROSS JOIN permissions p
    WHERE r.name = 'CASHIER' AND p.code IN (
        'BILL_CREATE', 'BILL_VIEW', 'DISCOUNT_APPLY',
        'PRODUCT_VIEW', 'PAYMENT_VIEW', 'SYNC_DEVICE'
    )
ON CONFLICT DO NOTHING;

-- INVENTORY_MANAGER: stock + products + purchasing + returns + suppliers.
INSERT INTO role_permissions (role_id, permission_id)
    SELECT r.id, p.id FROM roles r CROSS JOIN permissions p
    WHERE r.name = 'INVENTORY_MANAGER' AND p.code IN (
        'STOCK_VIEW', 'STOCK_ADJUST', 'PRODUCT_VIEW', 'PRODUCT_CREATE', 'PRODUCT_EDIT',
        'PRICE_CHANGE',
        'PURCHASE_CREATE', 'PURCHASE_RECEIVE', 'PURCHASE_VIEW',
        'SUPPLIER_MANAGE', 'RETURN_CREATE', 'SYNC_DEVICE'
    )
ON CONFLICT DO NOTHING;

-- ACCOUNTANT: financial visibility.
INSERT INTO role_permissions (role_id, permission_id)
    SELECT r.id, p.id FROM roles r CROSS JOIN permissions p
    WHERE r.name = 'ACCOUNTANT' AND p.code IN (
        'BILL_VIEW', 'REPORT_VIEW', 'REPORT_PROFIT', 'EXPENSE_MANAGE',
        'STOCK_VIEW', 'PRODUCT_VIEW', 'PAYMENT_VIEW', 'SYNC_DEVICE'
    )
ON CONFLICT DO NOTHING;

COMMIT;
