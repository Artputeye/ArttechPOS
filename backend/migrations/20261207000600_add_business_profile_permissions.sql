-- Manager-only access to business and branch identity configuration.
INSERT INTO permission (id, code, description) VALUES
    ('00000000-0000-4000-8000-000000000107', 'business.read', 'View business and branch profile settings.'),
    ('00000000-0000-4000-8000-000000000108', 'business.update', 'Create or update business and branch profile settings.')
ON CONFLICT (code) DO NOTHING;

INSERT INTO role_permission (role_id, permission_id)
SELECT r.id, p.id
FROM role r
CROSS JOIN permission p
WHERE r.code = 'manager'
  AND p.code IN ('business.read', 'business.update')
ON CONFLICT DO NOTHING;
