CREATE TABLE offline_passkey_registration (
    id UUID PRIMARY KEY,
    user_id UUID NOT NULL REFERENCES app_user(id) ON DELETE RESTRICT,
    device_id UUID NOT NULL REFERENCES pos_device(id) ON DELETE RESTRICT,
    state JSONB NOT NULL,
    expires_at TIMESTAMPTZ NOT NULL,
    consumed_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
CREATE INDEX ix_offline_passkey_registration_expiry
    ON offline_passkey_registration (expires_at);

CREATE TABLE offline_passkey_credential (
    id UUID PRIMARY KEY,
    user_id UUID NOT NULL REFERENCES app_user(id) ON DELETE RESTRICT,
    device_id UUID NOT NULL REFERENCES pos_device(id) ON DELETE RESTRICT,
    credential_id BYTEA NOT NULL UNIQUE,
    passkey JSONB NOT NULL,
    public_key_x BYTEA NOT NULL CHECK (octet_length(public_key_x) = 32),
    public_key_y BYTEA NOT NULL CHECK (octet_length(public_key_y) = 32),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    last_used_at TIMESTAMPTZ,
    revoked_at TIMESTAMPTZ
);
CREATE INDEX ix_offline_passkey_user_device
    ON offline_passkey_credential (user_id, device_id, created_at DESC)
    WHERE revoked_at IS NULL;
CREATE INDEX ix_offline_passkey_device_active
    ON offline_passkey_credential (device_id, created_at DESC)
    WHERE revoked_at IS NULL;
