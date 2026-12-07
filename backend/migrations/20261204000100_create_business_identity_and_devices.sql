-- ArttechPOS schema foundation: business, identity, devices, and audit.
-- UUIDs are supplied by the application. Seed IDs below are stable reserved UUIDs.

CREATE TABLE business_profile (
    id UUID PRIMARY KEY,
    legal_name VARCHAR(250) NOT NULL,
    trade_name VARCHAR(250),
    tax_id VARCHAR(20) NOT NULL,
    head_office_code VARCHAR(10),
    address_line TEXT NOT NULL,
    subdistrict VARCHAR(120),
    district VARCHAR(120),
    province VARCHAR(120),
    postal_code VARCHAR(10),
    phone VARCHAR(50),
    email VARCHAR(254),
    vat_registered BOOLEAN NOT NULL DEFAULT FALSE,
    is_active BOOLEAN NOT NULL DEFAULT TRUE,
    default_currency CHAR(3) NOT NULL DEFAULT 'THB',
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE UNIQUE INDEX ux_business_profile_one_active
    ON business_profile (is_active)
    WHERE is_active = TRUE;
CREATE INDEX ix_business_profile_tax_id
    ON business_profile (tax_id);

CREATE TABLE branch_profile (
    id UUID PRIMARY KEY,
    branch_code VARCHAR(20) NOT NULL UNIQUE,
    name VARCHAR(200) NOT NULL,
    is_head_office BOOLEAN NOT NULL DEFAULT TRUE,
    address_line TEXT,
    subdistrict VARCHAR(120),
    district VARCHAR(120),
    province VARCHAR(120),
    postal_code VARCHAR(10),
    phone VARCHAR(50),
    email VARCHAR(254),
    is_active BOOLEAN NOT NULL DEFAULT TRUE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE UNIQUE INDEX ux_branch_profile_one_active
    ON branch_profile (is_active)
    WHERE is_active = TRUE;

CREATE TABLE app_user (
    id UUID PRIMARY KEY,
    username VARCHAR(80) NOT NULL UNIQUE,
    email VARCHAR(254) UNIQUE,
    password_hash TEXT NOT NULL,
    display_name VARCHAR(160) NOT NULL,
    is_active BOOLEAN NOT NULL DEFAULT TRUE,
    last_login_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE role (
    id UUID PRIMARY KEY,
    code VARCHAR(60) NOT NULL UNIQUE,
    name VARCHAR(120) NOT NULL
);

CREATE TABLE permission (
    id UUID PRIMARY KEY,
    code VARCHAR(100) NOT NULL UNIQUE,
    description TEXT
);

CREATE TABLE user_role (
    user_id UUID NOT NULL REFERENCES app_user(id) ON DELETE RESTRICT,
    role_id UUID NOT NULL REFERENCES role(id) ON DELETE RESTRICT,
    PRIMARY KEY (user_id, role_id)
);

CREATE TABLE role_permission (
    role_id UUID NOT NULL REFERENCES role(id) ON DELETE RESTRICT,
    permission_id UUID NOT NULL REFERENCES permission(id) ON DELETE RESTRICT,
    PRIMARY KEY (role_id, permission_id)
);

CREATE INDEX ix_user_role_role_id ON user_role (role_id);
CREATE INDEX ix_role_permission_permission_id ON role_permission (permission_id);

CREATE TABLE refresh_token (
    id UUID PRIMARY KEY,
    user_id UUID NOT NULL REFERENCES app_user(id) ON DELETE RESTRICT,
    token_hash TEXT NOT NULL UNIQUE,
    expires_at TIMESTAMPTZ NOT NULL,
    revoked_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX ix_refresh_token_user_id ON refresh_token (user_id);
CREATE INDEX ix_refresh_token_expires_at ON refresh_token (expires_at);

CREATE TABLE pos_device (
    id UUID PRIMARY KEY,
    branch_id UUID NOT NULL REFERENCES branch_profile(id) ON DELETE RESTRICT,
    device_code VARCHAR(80) NOT NULL UNIQUE,
    display_name VARCHAR(120) NOT NULL,
    platform VARCHAR(40) NOT NULL,
    app_version VARCHAR(40),
    registered_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    last_seen_at TIMESTAMPTZ,
    revoked_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX ix_pos_device_branch_id ON pos_device (branch_id);

CREATE TABLE audit_log (
    id UUID PRIMARY KEY,
    actor_user_id UUID REFERENCES app_user(id) ON DELETE RESTRICT,
    device_id UUID REFERENCES pos_device(id) ON DELETE RESTRICT,
    action VARCHAR(100) NOT NULL,
    entity_type VARCHAR(80) NOT NULL,
    entity_id UUID,
    reason TEXT,
    before_data JSONB,
    after_data JSONB,
    occurred_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    request_id UUID
);

CREATE INDEX ix_audit_log_actor_time
    ON audit_log (actor_user_id, occurred_at DESC);
CREATE INDEX ix_audit_log_entity
    ON audit_log (entity_type, entity_id, occurred_at DESC);

CREATE INDEX ix_audit_log_device_time
    ON audit_log (device_id, occurred_at DESC);

-- Stable seed IDs keep built-in roles/permission references deterministic.
INSERT INTO role (id, code, name) VALUES
    ('00000000-0000-4000-8000-000000000001', 'manager', 'Manager'),
    ('00000000-0000-4000-8000-000000000002', 'cashier', 'Cashier');

INSERT INTO permission (id, code, description) VALUES
    ('00000000-0000-4000-8000-000000000101',
     'inventory.negative_stock.override',
     'Approve a sale that would make stock negative.');

INSERT INTO role_permission (role_id, permission_id)
VALUES (
    '00000000-0000-4000-8000-000000000001',
    '00000000-0000-4000-8000-000000000101'
);

-- Audit history is append-only. Corrections are represented by new events.
CREATE FUNCTION reject_immutable_mutation()
RETURNS trigger
LANGUAGE plpgsql
AS $$
BEGIN
    RAISE EXCEPTION 'Rows in table % are immutable', TG_TABLE_NAME
        USING ERRCODE = '55000';
END;
$$;

CREATE TRIGGER trg_audit_log_immutable
BEFORE UPDATE OR DELETE ON audit_log
FOR EACH ROW EXECUTE FUNCTION reject_immutable_mutation();
