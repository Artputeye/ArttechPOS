-- Immutable receipt identity snapshots, compensating sale adjustments, and controlled tax administration.
CREATE SEQUENCE pos_sale_adjustment_number_seq;
ALTER TABLE pos_sale
    ADD COLUMN business_legal_name VARCHAR(250),
    ADD COLUMN business_trade_name VARCHAR(250),
    ADD COLUMN business_tax_id VARCHAR(20),
    ADD COLUMN business_address TEXT,
    ADD COLUMN branch_code VARCHAR(20),
    ADD COLUMN branch_name VARCHAR(200),
    ADD COLUMN branch_address TEXT,
    ADD COLUMN cashier_display_name VARCHAR(160);

ALTER TABLE pos_sale_item
    ADD COLUMN track_stock_snapshot BOOLEAN NOT NULL DEFAULT TRUE;

CREATE TABLE pos_sale_adjustment (
    id UUID PRIMARY KEY,
    adjustment_no VARCHAR(48) NOT NULL UNIQUE,
    idempotency_key UUID NOT NULL UNIQUE,
    sale_id UUID NOT NULL REFERENCES pos_sale(id) ON DELETE RESTRICT,
    adjustment_type VARCHAR(20) NOT NULL CHECK (adjustment_type IN ('void','refund')),
    reason TEXT NOT NULL CHECK (length(trim(reason)) BETWEEN 10 AND 500),
    refund_total NUMERIC(18,4) NOT NULL CHECK (refund_total >= 0),
    created_by UUID NOT NULL REFERENCES app_user(id) ON DELETE RESTRICT,
    occurred_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
CREATE INDEX ix_pos_sale_adjustment_sale ON pos_sale_adjustment(sale_id, occurred_at DESC);

CREATE TABLE pos_sale_adjustment_item (
    id UUID PRIMARY KEY,
    adjustment_id UUID NOT NULL REFERENCES pos_sale_adjustment(id) ON DELETE RESTRICT,
    sale_item_id UUID NOT NULL REFERENCES pos_sale_item(id) ON DELETE RESTRICT,
    product_id UUID NOT NULL REFERENCES product(id) ON DELETE RESTRICT,
    product_unit_id UUID NOT NULL REFERENCES product_unit(id) ON DELETE RESTRICT,
    returned_quantity NUMERIC(18,4) NOT NULL CHECK (returned_quantity > 0),
    entered_unit_code VARCHAR(30) NOT NULL,
    entered_unit_name VARCHAR(80) NOT NULL,
    conversion_factor NUMERIC(18,4) NOT NULL CHECK (conversion_factor > 0),
    base_quantity NUMERIC(18,4) NOT NULL CHECK (base_quantity > 0),
    base_unit_code VARCHAR(30) NOT NULL,
    base_unit_name VARCHAR(80) NOT NULL,
    refund_amount NUMERIC(18,4) NOT NULL CHECK (refund_amount >= 0),
    track_stock_snapshot BOOLEAN NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
CREATE INDEX ix_pos_sale_adjustment_item_sale_item ON pos_sale_adjustment_item(sale_item_id);

CREATE TABLE pos_sale_refund_payment (
    id UUID PRIMARY KEY,
    adjustment_id UUID NOT NULL REFERENCES pos_sale_adjustment(id) ON DELETE RESTRICT,
    method VARCHAR(30) NOT NULL CHECK (method IN ('cash','bank_transfer','promptpay_qr','credit_debit_card','e_wallet')),
    amount NUMERIC(18,4) NOT NULL CHECK (amount > 0),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TRIGGER trg_pos_sale_adjustment_immutable
BEFORE UPDATE OR DELETE ON pos_sale_adjustment
FOR EACH ROW EXECUTE FUNCTION reject_immutable_mutation();
CREATE TRIGGER trg_pos_sale_adjustment_item_immutable
BEFORE UPDATE OR DELETE ON pos_sale_adjustment_item
FOR EACH ROW EXECUTE FUNCTION reject_immutable_mutation();
CREATE TRIGGER trg_pos_sale_refund_payment_immutable
BEFORE UPDATE OR DELETE ON pos_sale_refund_payment
FOR EACH ROW EXECUTE FUNCTION reject_immutable_mutation();

INSERT INTO permission (id, code, description) VALUES
 ('00000000-0000-4000-8000-000000000115','sales.refund','Void sales and record item returns/refunds.'),
 ('00000000-0000-4000-8000-000000000116','tax.manage','View and append tax registration configuration versions.')
ON CONFLICT (code) DO NOTHING;

INSERT INTO role_permission (role_id, permission_id)
SELECT r.id,p.id FROM role r CROSS JOIN permission p
WHERE r.code='manager' AND p.code IN ('sales.refund','tax.manage')
ON CONFLICT DO NOTHING;
