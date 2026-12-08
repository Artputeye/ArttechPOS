-- Password self-service and manager-assisted reset.
ALTER TABLE app_user
    ADD COLUMN password_reset_required BOOLEAN NOT NULL DEFAULT FALSE;

INSERT INTO permission (id, code, description)
VALUES (
    '00000000-0000-4000-8000-000000000102',
    'users.password.reset',
    'Reset a staff account password and revoke its active refresh sessions.'
)
ON CONFLICT (code) DO NOTHING;

INSERT INTO role_permission (role_id, permission_id)
SELECT r.id, p.id
FROM role r
CROSS JOIN permission p
WHERE r.code = 'manager'
  AND p.code = 'users.password.reset'
ON CONFLICT DO NOTHING;
