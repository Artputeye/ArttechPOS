-- Incrementing this value invalidates every previously issued access token.
ALTER TABLE app_user
    ADD COLUMN auth_version BIGINT NOT NULL DEFAULT 0
    CHECK (auth_version >= 0);
