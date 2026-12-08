-- Bind an idempotency key to one exact normalized checkout payload.
-- Legacy online sales retain NULL; all new checkouts store a SHA-256 fingerprint.
ALTER TABLE pos_sale
    ADD COLUMN request_hash BYTEA,
    ADD CONSTRAINT ck_pos_sale_request_hash_length
        CHECK (request_hash IS NULL OR octet_length(request_hash) = 32);
