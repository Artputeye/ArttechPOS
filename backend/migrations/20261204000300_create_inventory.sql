-- Shared stock pool and append-only inventory movement history.
-- Every quantity is expressed in the product's configured base unit.

CREATE TABLE stock_balance (
    product_id UUID PRIMARY KEY REFERENCES product(id) ON DELETE RESTRICT,
    quantity_on_hand NUMERIC(18,4) NOT NULL DEFAULT 0,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE stock_movement (
    id UUID PRIMARY KEY,
    product_id UUID NOT NULL REFERENCES product(id) ON DELETE RESTRICT,
    movement_type VARCHAR(30) NOT NULL
        CHECK (movement_type IN ('receipt', 'sale', 'return', 'adjustment', 'reversal')),
    quantity_delta NUMERIC(18,4) NOT NULL CHECK (quantity_delta <> 0),
    unit_cost NUMERIC(18,4) CHECK (unit_cost IS NULL OR unit_cost >= 0),
    source_type VARCHAR(40) NOT NULL,
    source_id UUID NOT NULL,
    occurred_at TIMESTAMPTZ NOT NULL,
    created_by UUID REFERENCES app_user(id) ON DELETE RESTRICT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX ix_stock_movement_product_time
    ON stock_movement (product_id, occurred_at DESC);
CREATE INDEX ix_stock_movement_source
    ON stock_movement (source_type, source_id);

CREATE TABLE stock_adjustment (
    id UUID PRIMARY KEY,
    adjustment_no VARCHAR(40) NOT NULL UNIQUE,
    status VARCHAR(20) NOT NULL
        CHECK (status IN ('draft', 'posted', 'void')),
    reason TEXT NOT NULL,
    occurred_at TIMESTAMPTZ,
    created_by UUID REFERENCES app_user(id) ON DELETE RESTRICT,
    posted_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE stock_adjustment_item (
    id UUID PRIMARY KEY,
    adjustment_id UUID NOT NULL REFERENCES stock_adjustment(id) ON DELETE RESTRICT,
    product_id UUID NOT NULL REFERENCES product(id) ON DELETE RESTRICT,
    quantity_delta NUMERIC(18,4) NOT NULL CHECK (quantity_delta <> 0),
    note TEXT
);

CREATE INDEX ix_stock_adjustment_item_adjustment
    ON stock_adjustment_item (adjustment_id);
CREATE INDEX ix_stock_adjustment_item_product
    ON stock_adjustment_item (product_id);

-- Posted inventory history is corrected with compensating movements, never edits.
CREATE TRIGGER trg_stock_movement_immutable
BEFORE UPDATE OR DELETE ON stock_movement
FOR EACH ROW EXECUTE FUNCTION reject_immutable_mutation();
