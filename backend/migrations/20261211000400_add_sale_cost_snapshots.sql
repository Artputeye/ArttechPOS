-- Preserve product cost at the time of each sale for reliable future gross-profit reporting.
-- Historical rows remain NULL because their original cost cannot be reconstructed safely.
ALTER TABLE pos_sale_item
    ADD COLUMN unit_cost_snapshot NUMERIC(18,4) CHECK (unit_cost_snapshot IS NULL OR unit_cost_snapshot >= 0),
    ADD COLUMN cost_total_snapshot NUMERIC(18,4) CHECK (cost_total_snapshot IS NULL OR cost_total_snapshot >= 0);
