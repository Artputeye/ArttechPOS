-- Atomic POS checkout, immutable sales/payment snapshots, and cashier permissions.
CREATE SEQUENCE pos_sale_number_seq;

CREATE TABLE pos_sale (
    id UUID PRIMARY KEY,
    sale_no VARCHAR(40) NOT NULL UNIQUE,
    idempotency_key UUID NOT NULL UNIQUE,
    branch_id UUID NOT NULL REFERENCES branch_profile(id) ON DELETE RESTRICT,
    cashier_id UUID NOT NULL REFERENCES app_user(id) ON DELETE RESTRICT,
    status VARCHAR(20) NOT NULL CHECK (status IN ('posted', 'void', 'refunded')),
    currency CHAR(3) NOT NULL DEFAULT 'THB',
    subtotal NUMERIC(18,4) NOT NULL CHECK (subtotal >= 0),
    discount_total NUMERIC(18,4) NOT NULL DEFAULT 0 CHECK (discount_total >= 0),
    tax_total NUMERIC(18,4) NOT NULL DEFAULT 0 CHECK (tax_total >= 0),
    grand_total NUMERIC(18,4) NOT NULL CHECK (grand_total >= 0),
    tax_status VARCHAR(30) NOT NULL DEFAULT 'not_configured',
    occurred_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    posted_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
CREATE INDEX ix_pos_sale_occurred_at ON pos_sale (occurred_at DESC);
CREATE INDEX ix_pos_sale_cashier_time ON pos_sale (cashier_id, occurred_at DESC);

CREATE TABLE pos_sale_item (
    id UUID PRIMARY KEY,
    sale_id UUID NOT NULL REFERENCES pos_sale(id) ON DELETE RESTRICT,
    product_id UUID NOT NULL REFERENCES product(id) ON DELETE RESTRICT,
    product_unit_id UUID NOT NULL REFERENCES product_unit(id) ON DELETE RESTRICT,
    sku VARCHAR(80) NOT NULL,
    product_name VARCHAR(250) NOT NULL,
    entered_quantity NUMERIC(18,4) NOT NULL CHECK (entered_quantity > 0),
    entered_unit_code VARCHAR(30) NOT NULL,
    entered_unit_name VARCHAR(80) NOT NULL,
    conversion_factor NUMERIC(18,4) NOT NULL CHECK (conversion_factor > 0),
    base_quantity NUMERIC(18,4) NOT NULL CHECK (base_quantity > 0),
    base_unit_code VARCHAR(30) NOT NULL,
    base_unit_name VARCHAR(80) NOT NULL,
    unit_price NUMERIC(18,4) NOT NULL CHECK (unit_price >= 0),
    discount_amount NUMERIC(18,4) NOT NULL DEFAULT 0 CHECK (discount_amount >= 0),
    tax_amount NUMERIC(18,4) NOT NULL DEFAULT 0 CHECK (tax_amount >= 0),
    line_total NUMERIC(18,4) NOT NULL CHECK (line_total >= 0),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
CREATE INDEX ix_pos_sale_item_sale ON pos_sale_item (sale_id);
CREATE INDEX ix_pos_sale_item_product ON pos_sale_item (product_id, sale_id);

CREATE TABLE pos_sale_payment (
    id UUID PRIMARY KEY,
    sale_id UUID NOT NULL REFERENCES pos_sale(id) ON DELETE RESTRICT,
    method VARCHAR(30) NOT NULL CHECK (method IN ('cash', 'bank_transfer', 'promptpay_qr', 'credit_debit_card', 'e_wallet')),
    amount NUMERIC(18,4) NOT NULL CHECK (amount > 0),
    amount_received NUMERIC(18,4),
    change_amount NUMERIC(18,4) NOT NULL DEFAULT 0 CHECK (change_amount >= 0),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CHECK (
      (method = 'cash' AND amount_received IS NOT NULL AND amount_received >= amount AND change_amount = amount_received - amount)
      OR
      (method <> 'cash' AND amount_received IS NULL AND change_amount = 0)
    )
);
CREATE INDEX ix_pos_sale_payment_sale ON pos_sale_payment (sale_id);

CREATE TRIGGER trg_pos_sale_immutable
BEFORE UPDATE OR DELETE ON pos_sale
FOR EACH ROW EXECUTE FUNCTION reject_immutable_mutation();
CREATE TRIGGER trg_pos_sale_item_immutable
BEFORE UPDATE OR DELETE ON pos_sale_item
FOR EACH ROW EXECUTE FUNCTION reject_immutable_mutation();
CREATE TRIGGER trg_pos_sale_payment_immutable
BEFORE UPDATE OR DELETE ON pos_sale_payment
FOR EACH ROW EXECUTE FUNCTION reject_immutable_mutation();

INSERT INTO permission (id, code, description) VALUES
 ('00000000-0000-4000-8000-000000000113','sales.read','View POS sales and recent receipts.'),
 ('00000000-0000-4000-8000-000000000114','sales.create','Create and post POS sales and payments.')
ON CONFLICT (code) DO NOTHING;

INSERT INTO role_permission (role_id, permission_id)
SELECT r.id,p.id FROM role r CROSS JOIN permission p
WHERE r.code='manager' AND p.code IN ('sales.read','sales.create')
ON CONFLICT DO NOTHING;

INSERT INTO role_permission (role_id, permission_id)
SELECT r.id,p.id FROM role r CROSS JOIN permission p
WHERE r.code='cashier' AND p.code IN ('sales.read','sales.create')
ON CONFLICT DO NOTHING;
