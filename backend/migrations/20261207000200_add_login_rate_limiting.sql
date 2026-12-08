-- Persistent login throttling buckets. Keys are SHA-256 digests; raw usernames and IPs are never stored.
CREATE TABLE auth_login_rate_limit (
    bucket_kind TEXT NOT NULL CHECK (bucket_kind IN ('account', 'ip')),
    bucket_key BYTEA NOT NULL CHECK (octet_length(bucket_key) = 32),
    window_started_at TIMESTAMPTZ NOT NULL,
    attempt_count INTEGER NOT NULL CHECK (attempt_count > 0),
    blocked_until TIMESTAMPTZ,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    PRIMARY KEY (bucket_kind, bucket_key)
);

CREATE INDEX ix_auth_login_rate_limit_updated_at
    ON auth_login_rate_limit (updated_at);

COMMENT ON TABLE auth_login_rate_limit IS
    'Stores hashed account/IP login throttling buckets; periodically prune old rows.';
