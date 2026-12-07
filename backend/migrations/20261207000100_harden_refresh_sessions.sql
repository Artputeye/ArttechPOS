-- Refresh-token rotation metadata. Existing rows (if any) are assigned independent families.
ALTER TABLE refresh_token
    ADD COLUMN family_id UUID;

UPDATE refresh_token
SET family_id = gen_random_uuid()
WHERE family_id IS NULL;

ALTER TABLE refresh_token
    ALTER COLUMN family_id SET NOT NULL;

CREATE INDEX ix_refresh_token_family_id ON refresh_token (family_id);
CREATE INDEX ix_refresh_token_active_user
    ON refresh_token (user_id, expires_at)
    WHERE revoked_at IS NULL;
