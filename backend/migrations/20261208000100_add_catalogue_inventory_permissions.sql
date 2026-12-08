-- Catalogue and inventory permissions. Master-data mutations are Manager-only in v1.
INSERT INTO permission (id, code, description) VALUES
    ('00000000-0000-4000-8000-000000000109', 'catalogue.read', 'View product catalogue and configurable units.'),
    ('00000000-0000-4000-8000-000000000110', 'catalogue.manage', 'Create and update categories, units, products, barcodes, and prices.'),
    ('00000000-0000-4000-8000-000000000111', 'inventory.read', 'View stock balances and movement history.'),
    ('00000000-0000-4000-8000-000000000112', 'inventory.manage', 'Receive stock and create stock adjustments.')
ON CONFLICT (code) DO NOTHING;

INSERT INTO role_permission (role_id, permission_id)
SELECT r.id, p.id
FROM role r
CROSS JOIN permission p
WHERE r.code = 'manager'
  AND p.code IN ('catalogue.read', 'catalogue.manage', 'inventory.read', 'inventory.manage')
ON CONFLICT DO NOTHING;

-- Cashiers can read the catalogue and stock needed by the sales workflow.
INSERT INTO role_permission (role_id, permission_id)
SELECT r.id, p.id
FROM role r
CROSS JOIN permission p
WHERE r.code = 'cashier'
  AND p.code IN ('catalogue.read', 'inventory.read')
ON CONFLICT DO NOTHING;
