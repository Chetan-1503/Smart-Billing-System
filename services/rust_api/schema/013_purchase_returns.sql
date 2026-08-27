-- ============================================================================
-- S-Mart ERP — Purchase Returns + Master Data Permissions (Migration 013)
-- ============================================================================

-- ===========================
-- 1. PURCHASE RETURNS
-- ===========================

CREATE TABLE IF NOT EXISTS purchase_returns (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    return_no TEXT NOT NULL UNIQUE,
    purchase_id UUID NOT NULL REFERENCES purchases(id),
    supplier_id UUID NOT NULL REFERENCES suppliers(id),
    store_id UUID REFERENCES stores(id),
    return_type TEXT NOT NULL DEFAULT 'DEFECTIVE',  -- DEFECTIVE, EXCESS, WRONG_DELIVERY, QUALITY
    subtotal NUMERIC(14, 2) NOT NULL DEFAULT 0.00,
    tax_amount NUMERIC(14, 2) NOT NULL DEFAULT 0.00,
    grand_total NUMERIC(14, 2) NOT NULL DEFAULT 0.00,
    reason TEXT,
    processed_by UUID REFERENCES users(id),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE IF NOT EXISTS purchase_return_items (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    purchase_return_id UUID NOT NULL REFERENCES purchase_returns(id) ON DELETE CASCADE,
    purchase_item_id UUID REFERENCES purchase_items(id),
    product_id UUID NOT NULL REFERENCES products(id),
    quantity INT NOT NULL,
    unit_cost NUMERIC(12, 2) NOT NULL,
    line_total NUMERIC(12, 2) NOT NULL,
    reason TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS idx_purchase_returns_supplier ON purchase_returns(supplier_id);
CREATE INDEX IF NOT EXISTS idx_purchase_returns_purchase ON purchase_returns(purchase_id);
CREATE INDEX IF NOT EXISTS idx_purchase_return_items_product ON purchase_return_items(product_id);

-- ===========================
-- 2. NEW RBAC PERMISSIONS
-- ===========================

INSERT INTO permissions (code, description, module) VALUES
    ('PURCHASE_RETURN_CREATE', 'Create purchase returns', 'purchases'),
    ('PURCHASE_RETURN_VIEW', 'View purchase returns', 'purchases'),
    ('SALES_RETURN_VIEW', 'View sales returns', 'returns'),
    ('TAX_CONFIGURE', 'Manage tax configuration', 'taxes'),
    ('CATEGORY_MANAGE', 'Manage product categories', 'products'),
    ('BRAND_MANAGE', 'Manage product brands', 'products'),
    ('UNIT_MANAGE', 'Manage product units', 'products')
ON CONFLICT (code) DO NOTHING;

-- ADMIN gets all new permissions
INSERT INTO role_permissions (role_id, permission_id)
    SELECT r.id, p.id FROM roles r CROSS JOIN permissions p
    WHERE r.name = 'ADMIN' AND p.code IN (
        'PURCHASE_RETURN_CREATE', 'PURCHASE_RETURN_VIEW',
        'SALES_RETURN_VIEW', 'TAX_CONFIGURE',
        'CATEGORY_MANAGE', 'BRAND_MANAGE', 'UNIT_MANAGE'
    )
ON CONFLICT DO NOTHING;

-- MANAGER gets most new permissions
INSERT INTO role_permissions (role_id, permission_id)
    SELECT r.id, p.id FROM roles r CROSS JOIN permissions p
    WHERE r.name = 'MANAGER' AND p.code IN (
        'PURCHASE_RETURN_CREATE', 'PURCHASE_RETURN_VIEW',
        'SALES_RETURN_VIEW', 'TAX_CONFIGURE',
        'CATEGORY_MANAGE', 'BRAND_MANAGE', 'UNIT_MANAGE'
    )
ON CONFLICT DO NOTHING;

-- OWNER gets everything (already has all via CROSS JOIN)

-- INVENTORY_MANAGER gets view permissions
INSERT INTO role_permissions (role_id, permission_id)
    SELECT r.id, p.id FROM roles r CROSS JOIN permissions p
    WHERE r.name = 'INVENTORY_MANAGER' AND p.code IN (
        'PURCHASE_RETURN_VIEW', 'PURCHASE_RETURN_CREATE',
        'CATEGORY_MANAGE', 'BRAND_MANAGE', 'UNIT_MANAGE'
    )
ON CONFLICT DO NOTHING;
