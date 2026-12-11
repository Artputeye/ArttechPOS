-- Product image metadata and product-scoped / buy-X-get-Y promotions.
ALTER TABLE product ADD COLUMN image_url TEXT;

ALTER TABLE promotion DROP CONSTRAINT IF EXISTS promotion_promotion_type_check;
ALTER TABLE promotion DROP CONSTRAINT IF EXISTS promotion_check;
ALTER TABLE promotion DROP CONSTRAINT IF EXISTS promotion_check1;
ALTER TABLE promotion DROP CONSTRAINT IF EXISTS promotion_check_1;
ALTER TABLE promotion ADD CONSTRAINT promotion_promotion_type_check
  CHECK (promotion_type IN ('display', 'percent', 'fixed', 'bogo'));
ALTER TABLE promotion ADD CONSTRAINT promotion_valid_window_check CHECK (ends_at > starts_at);
ALTER TABLE promotion ADD COLUMN product_id UUID REFERENCES product(id) ON DELETE RESTRICT;
ALTER TABLE promotion ADD COLUMN buy_quantity NUMERIC(18,4);
ALTER TABLE promotion ADD COLUMN get_quantity NUMERIC(18,4);
ALTER TABLE promotion ADD CONSTRAINT promotion_discount_shape_check CHECK (
  (promotion_type = 'display' AND discount_value IS NULL AND product_id IS NULL AND buy_quantity IS NULL AND get_quantity IS NULL)
  OR (promotion_type IN ('percent', 'fixed') AND discount_value > 0 AND buy_quantity IS NULL AND get_quantity IS NULL)
  OR (promotion_type = 'bogo' AND product_id IS NOT NULL AND discount_value IS NULL
      AND buy_quantity > 0 AND get_quantity > 0 AND minimum_subtotal = 0)
);
CREATE INDEX ix_promotion_product_scope ON promotion (product_id, promotion_type, is_active, starts_at, ends_at, priority DESC);
