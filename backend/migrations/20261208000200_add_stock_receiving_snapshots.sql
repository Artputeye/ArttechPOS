-- Posted receiving documents and immutable unit-conversion snapshots for inventory movements.

ALTER TABLE stock_movement
    ADD COLUMN product_unit_id UUID REFERENCES product_unit(id) ON DELETE RESTRICT,
    ADD COLUMN entered_quantity NUMERIC(18,4),
    ADD COLUMN entered_unit_code VARCHAR(30),
    ADD COLUMN entered_unit_name VARCHAR(80),
    ADD COLUMN conversion_factor NUMERIC(18,4),
    ADD COLUMN base_unit_code VARCHAR(30),
    ADD COLUMN base_unit_name VARCHAR(80);

ALTER TABLE stock_adjustment_item
    ADD COLUMN product_unit_id UUID REFERENCES product_unit(id) ON DELETE RESTRICT,
    ADD COLUMN entered_quantity NUMERIC(18,4),
    ADD COLUMN entered_unit_code VARCHAR(30),
    ADD COLUMN entered_unit_name VARCHAR(80),
    ADD COLUMN conversion_factor NUMERIC(18,4),
    ADD COLUMN base_unit_code VARCHAR(30),
    ADD COLUMN base_unit_name VARCHAR(80);

CREATE TABLE stock_receipt (
    id UUID PRIMARY KEY,
    receipt_no VARCHAR(40) NOT NULL UNIQUE,
    status VARCHAR(20) NOT NULL CHECK (status = 'posted'),
    supplier_reference VARCHAR(120),
    notes TEXT,
    occurred_at TIMESTAMPTZ NOT NULL,
    created_by UUID REFERENCES app_user(id) ON DELETE RESTRICT,
    posted_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE stock_receipt_item (
    id UUID PRIMARY KEY,
    receipt_id UUID NOT NULL REFERENCES stock_receipt(id) ON DELETE RESTRICT,
    product_id UUID NOT NULL REFERENCES product(id) ON DELETE RESTRICT,
    product_unit_id UUID NOT NULL REFERENCES product_unit(id) ON DELETE RESTRICT,
    entered_quantity NUMERIC(18,4) NOT NULL CHECK (entered_quantity > 0),
    entered_unit_code VARCHAR(30) NOT NULL,
    entered_unit_name VARCHAR(80) NOT NULL,
    conversion_factor NUMERIC(18,4) NOT NULL CHECK (conversion_factor > 0),
    base_quantity NUMERIC(18,4) NOT NULL CHECK (base_quantity > 0),
    base_unit_code VARCHAR(30) NOT NULL,
    base_unit_name VARCHAR(80) NOT NULL,
    entered_unit_cost NUMERIC(18,4) CHECK (entered_unit_cost IS NULL OR entered_unit_cost >= 0),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX ix_stock_receipt_occurred_at ON stock_receipt (occurred_at DESC);
CREATE INDEX ix_stock_receipt_item_product ON stock_receipt_item (product_id, receipt_id);

CREATE TRIGGER trg_stock_receipt_immutable
BEFORE UPDATE OR DELETE ON stock_receipt
FOR EACH ROW EXECUTE FUNCTION reject_immutable_mutation();

CREATE TRIGGER trg_stock_receipt_item_immutable
BEFORE UPDATE OR DELETE ON stock_receipt_item
FOR EACH ROW EXECUTE FUNCTION reject_immutable_mutation();

CREATE FUNCTION reject_posted_adjustment_item_mutation()
RETURNS TRIGGER AS $$
BEGIN
    IF EXISTS (SELECT 1 FROM stock_adjustment WHERE id = COALESCE(OLD.adjustment_id, NEW.adjustment_id) AND status = 'posted') THEN
        RAISE EXCEPTION 'Posted stock adjustment items are immutable';
    END IF;
    RETURN COALESCE(NEW, OLD);
END;
$$ LANGUAGE plpgsql;

CREATE TRIGGER trg_posted_stock_adjustment_item_immutable
BEFORE UPDATE OR DELETE ON stock_adjustment_item
FOR EACH ROW EXECUTE FUNCTION reject_posted_adjustment_item_mutation();
