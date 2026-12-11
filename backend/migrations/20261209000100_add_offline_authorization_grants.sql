CREATE TABLE offline_authorization_grant (
    id UUID PRIMARY KEY,
    user_id UUID NOT NULL REFERENCES app_user(id) ON DELETE RESTRICT,
    device_id UUID NOT NULL REFERENCES pos_device(id) ON DELETE RESTRICT,
    passkey_credential_id UUID NOT NULL REFERENCES offline_passkey_credential(id) ON DELETE RESTRICT,
    snapshot_id UUID NOT NULL REFERENCES offline_snapshot_issue(id) ON DELETE RESTRICT,
    key_id VARCHAR(64) NOT NULL,
    payload JSONB NOT NULL,
    payload_hash BYTEA NOT NULL CHECK (octet_length(payload_hash) = 32),
    issued_at TIMESTAMPTZ NOT NULL,
    expires_at TIMESTAMPTZ NOT NULL,
    revoked_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT ck_offline_authorization_grant_expiry CHECK (expires_at > issued_at)
);

CREATE INDEX ix_offline_authorization_grant_device_active
    ON offline_authorization_grant (device_id, user_id, expires_at DESC)
    WHERE revoked_at IS NULL;

CREATE INDEX ix_offline_authorization_grant_expiry
    ON offline_authorization_grant (expires_at);
