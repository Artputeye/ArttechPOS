-- Bind a PWA installation to a cashier and a non-exportable P-256 device key.
ALTER TABLE pos_device
    ADD COLUMN assigned_user_id UUID REFERENCES app_user(id) ON DELETE RESTRICT,
    ADD COLUMN public_key_x BYTEA,
    ADD COLUMN public_key_y BYTEA,
    ADD COLUMN last_snapshot_at TIMESTAMPTZ,
    ADD CONSTRAINT ck_pos_device_public_key_pair CHECK (
        (public_key_x IS NULL AND public_key_y IS NULL)
        OR
        (octet_length(public_key_x) = 32 AND octet_length(public_key_y) = 32)
    );

CREATE INDEX ix_pos_device_assigned_user
    ON pos_device (assigned_user_id, registered_at DESC);

CREATE TABLE offline_device_challenge (
    id UUID PRIMARY KEY,
    device_id UUID NOT NULL REFERENCES pos_device(id) ON DELETE RESTRICT,
    user_id UUID NOT NULL REFERENCES app_user(id) ON DELETE RESTRICT,
    nonce BYTEA NOT NULL CHECK (octet_length(nonce) = 32),
    expires_at TIMESTAMPTZ NOT NULL,
    consumed_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
CREATE INDEX ix_offline_device_challenge_expiry
    ON offline_device_challenge (expires_at);

CREATE TABLE offline_snapshot_issue (
    id UUID PRIMARY KEY,
    device_id UUID NOT NULL REFERENCES pos_device(id) ON DELETE RESTRICT,
    user_id UUID NOT NULL REFERENCES app_user(id) ON DELETE RESTRICT,
    payload_hash BYTEA NOT NULL CHECK (octet_length(payload_hash) = 32),
    issued_at TIMESTAMPTZ NOT NULL,
    expires_at TIMESTAMPTZ NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
CREATE INDEX ix_offline_snapshot_device_time
    ON offline_snapshot_issue (device_id, issued_at DESC);
CREATE INDEX ix_offline_snapshot_expiry
    ON offline_snapshot_issue (expires_at);

INSERT INTO permission (id, code, description) VALUES
 ('00000000-0000-4000-8000-000000000117','offline.devices.manage','Enroll, list and revoke offline POS devices.'),
 ('00000000-0000-4000-8000-000000000118','offline.snapshot.issue','Request a signed, device-bound offline catalogue snapshot.')
ON CONFLICT (code) DO NOTHING;

INSERT INTO role_permission (role_id, permission_id)
SELECT r.id,p.id FROM role r CROSS JOIN permission p
WHERE r.code='manager' AND p.code IN ('offline.devices.manage','offline.snapshot.issue')
ON CONFLICT DO NOTHING;

INSERT INTO role_permission (role_id, permission_id)
SELECT r.id,p.id FROM role r CROSS JOIN permission p
WHERE r.code='cashier' AND p.code='offline.snapshot.issue'
ON CONFLICT DO NOTHING;
