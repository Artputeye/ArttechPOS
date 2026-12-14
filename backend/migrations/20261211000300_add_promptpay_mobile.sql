ALTER TABLE business_profile
    ADD COLUMN promptpay_phone VARCHAR(10);

ALTER TABLE business_profile
    ADD CONSTRAINT ck_business_profile_promptpay_phone
    CHECK (
        promptpay_phone IS NULL
        OR promptpay_phone ~ '^0[689][0-9]{8}$'
    );
