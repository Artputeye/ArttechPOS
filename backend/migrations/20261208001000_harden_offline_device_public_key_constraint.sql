-- Require both coordinates or neither; SQL CHECK treats NULL as unknown, so guard explicitly.
ALTER TABLE pos_device
    DROP CONSTRAINT ck_pos_device_public_key_pair;

ALTER TABLE pos_device
    ADD CONSTRAINT ck_pos_device_public_key_pair CHECK (
        (public_key_x IS NULL AND public_key_y IS NULL)
        OR
        (
            public_key_x IS NOT NULL
            AND public_key_y IS NOT NULL
            AND octet_length(public_key_x) = 32
            AND octet_length(public_key_y) = 32
        )
    );
