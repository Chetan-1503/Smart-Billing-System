-- ============================================================================
-- S-Mart ERP — Seed default store and admin user (Migration 005)
-- ============================================================================
-- Bootstrap account: username = admin, password = admin123 (Argon2id, matches
-- Argon2::default() used by src/auth/mod.rs: m=19456, t=2, p=1).
-- Change this password after first login.
-- ============================================================================

-- Default store
INSERT INTO stores (id, code, name, is_active)
VALUES ('00000000-0000-0000-0000-000000000001', 'STORE-01', 'S-Mart Main Branch', TRUE)
ON CONFLICT (code) DO NOTHING;

-- Bootstrap admin user
INSERT INTO users (id, username, password_hash, full_name, role, store_id, is_active)
VALUES (
    gen_random_uuid(),
    'admin',
    '$argon2id$v=19$m=19456,t=2,p=1$hpj7T2pc4/qTB3sEkH0x9A$X5TDrkfovh3u+Cl7NN1sDH0t8gIPbDa111Ucs8/AC5A',
    'Administrator',
    'admin',
    '00000000-0000-0000-0000-000000000001',
    TRUE
)
ON CONFLICT (username) DO NOTHING;