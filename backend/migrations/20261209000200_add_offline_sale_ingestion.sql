CREATE TABLE offline_sale_ingestion (
    id UUID PRIMARY KEY,
    device_id UUID NOT NULL REFERENCES pos_device(id) ON DELETE RESTRICT,
    user_id UUID NOT NULL REFERENCES app_user(id) ON DELETE RESTRICT,
    grant_id UUID NOT NULL REFERENCES offline_authorization_grant(id) ON DELETE RESTRICT,
    snapshot_id UUID NOT NULL REFERENCES offline_snapshot_issue(id) ON DELETE RESTRICT,
    offline_sale_id UUID NOT NULL,
    idempotency_key UUID NOT NULL UNIQUE,
    request_hash BYTEA NOT NULL CHECK (octet_length(request_hash) = 32),
    sale_id UUID NOT NULL UNIQUE REFERENCES pos_sale(id) ON DELETE RESTRICT,
    acknowledgement JSONB NOT NULL,
    accepted_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT uq_offline_sale_ingestion_device_event UNIQUE (device_id, offline_sale_id)
);

CREATE INDEX ix_offline_sale_ingestion_user_time
    ON offline_sale_ingestion (user_id, accepted_at DESC);

CREATE INDEX ix_offline_sale_ingestion_grant
    ON offline_sale_ingestion (grant_id, accepted_at DESC);
