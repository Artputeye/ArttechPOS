-- Manager-only staff account administration permissions.
INSERT INTO permission (id, code, description) VALUES
    ('00000000-0000-4000-8000-000000000103', 'users.read', 'View staff accounts.'),
    ('00000000-0000-4000-8000-000000000104', 'users.create', 'Create staff accounts.'),
    ('00000000-0000-4000-8000-000000000105', 'users.update', 'Activate or deactivate staff accounts.'),
    ('00000000-0000-4000-8000-000000000106', 'users.roles.assign', 'Assign staff roles.')
ON CONFLICT (code) DO NOTHING;

INSERT INTO role_permission (role_id, permission_id)
SELECT r.id, p.id
FROM role r
CROSS JOIN permission p
WHERE r.code = 'manager'
  AND p.code IN ('users.read', 'users.create', 'users.update', 'users.roles.assign')
ON CONFLICT DO NOTHING;
