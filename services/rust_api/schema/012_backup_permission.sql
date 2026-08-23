-- 012: Dedicated permission for backup/restore administration.

INSERT INTO permissions (code, description, module)
VALUES ('BACKUP_RESTORE', 'Create and restore database backups', 'admin')
ON CONFLICT (code) DO NOTHING;

-- Only OWNER and ADMIN get it by default.
INSERT INTO role_permissions (role_id, permission_id)
SELECT r.id, p.id
FROM roles r, permissions p
WHERE p.code = 'BACKUP_RESTORE' AND r.name IN ('OWNER', 'ADMIN')
ON CONFLICT DO NOTHING;

GRANT SELECT ON permissions TO smart_billing;
