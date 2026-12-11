-- Manager-managed customer display campaigns and POS discount promotions.
CREATE TABLE promotion (
    id UUID PRIMARY KEY,
    promotion_type VARCHAR(20) NOT NULL CHECK (promotion_type IN ('display', 'percent', 'fixed')),
    title VARCHAR(160) NOT NULL,
    description TEXT,
    image_url TEXT,
    discount_value NUMERIC(18,4),
    minimum_subtotal NUMERIC(18,4) NOT NULL DEFAULT 0 CHECK (minimum_subtotal >= 0),
    starts_at TIMESTAMPTZ NOT NULL,
    ends_at TIMESTAMPTZ NOT NULL,
    priority INTEGER NOT NULL DEFAULT 0,
    is_active BOOLEAN NOT NULL DEFAULT TRUE,
    created_by UUID NOT NULL REFERENCES app_user(id) ON DELETE RESTRICT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CHECK (ends_at > starts_at),
    CHECK (
      (promotion_type = 'display' AND discount_value IS NULL)
      OR (promotion_type = 'percent' AND discount_value > 0 AND discount_value <= 100)
      OR (promotion_type = 'fixed' AND discount_value > 0)
    )
);
CREATE INDEX ix_promotion_active_window ON promotion (promotion_type, is_active, starts_at, ends_at, priority DESC);
ALTER TABLE pos_sale ADD COLUMN promotion_id UUID REFERENCES promotion(id) ON DELETE RESTRICT;
ALTER TABLE pos_sale ADD COLUMN promotion_title_snapshot VARCHAR(160);

INSERT INTO permission (id, code, description) VALUES
 ('00000000-0000-4000-8000-000000000121','promotions.read','View and manage promotion campaigns.'),
 ('00000000-0000-4000-8000-000000000122','promotions.create','Create and update promotion campaigns.')
ON CONFLICT (code) DO NOTHING;
INSERT INTO role_permission (role_id, permission_id)
SELECT r.id,p.id FROM role r CROSS JOIN permission p
WHERE r.code='manager' AND p.code IN ('promotions.read','promotions.create')
ON CONFLICT DO NOTHING;
