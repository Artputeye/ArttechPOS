-- Preserve unit precision as part of the posted sale snapshot for exact partial returns.
ALTER TABLE pos_sale_item
    ADD COLUMN entered_unit_precision SMALLINT NOT NULL DEFAULT 4
        CHECK (entered_unit_precision BETWEEN 0 AND 4),
    ADD COLUMN base_unit_precision SMALLINT NOT NULL DEFAULT 4
        CHECK (base_unit_precision BETWEEN 0 AND 4);
