-- Product catalogue, configurable units, barcodes, and price lists.
-- Conversion factors are product-specific and map directly to the product base unit.

CREATE TABLE category (
    id UUID PRIMARY KEY,
    parent_id UUID REFERENCES category(id) ON DELETE RESTRICT,
    code VARCHAR(60) UNIQUE,
    name VARCHAR(160) NOT NULL,
    is_active BOOLEAN NOT NULL DEFAULT TRUE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX ix_category_parent_id ON category (parent_id);

CREATE TABLE unit (
    id UUID PRIMARY KEY,
    code VARCHAR(30) NOT NULL UNIQUE,
    name VARCHAR(80) NOT NULL,
    decimal_places SMALLINT NOT NULL DEFAULT 0
        CHECK (decimal_places BETWEEN 0 AND 4),
    is_active BOOLEAN NOT NULL DEFAULT TRUE,
    sort_order SMALLINT NOT NULL DEFAULT 0,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- Common units are editable master-data rows, not application enums.
INSERT INTO unit (id, code, name, decimal_places, sort_order) VALUES
    ('00000000-0000-4000-8000-000000000201', 'EA', 'Each', 0, 10),
    ('00000000-0000-4000-8000-000000000202', 'BTL', 'Bottle', 0, 20),
    ('00000000-0000-4000-8000-000000000203', 'CASE', 'Case', 0, 30),
    ('00000000-0000-4000-8000-000000000204', 'PACK', 'Pack', 0, 40),
    ('00000000-0000-4000-8000-000000000205', 'KG', 'Kilogram', 3, 50),
    ('00000000-0000-4000-8000-000000000206', 'G', 'Gram', 0, 60),
    ('00000000-0000-4000-8000-000000000207', 'L', 'Litre', 3, 70),
    ('00000000-0000-4000-8000-000000000208', 'ML', 'Millilitre', 0, 80);

CREATE TABLE product (
    id UUID PRIMARY KEY,
    category_id UUID REFERENCES category(id) ON DELETE RESTRICT,
    base_unit_id UUID NOT NULL REFERENCES unit(id) ON DELETE RESTRICT,
    sku VARCHAR(80) NOT NULL UNIQUE,
    name VARCHAR(250) NOT NULL,
    description TEXT,
    product_type VARCHAR(20) NOT NULL CHECK (product_type IN ('stock', 'service')),
    cost_price NUMERIC(18,4) NOT NULL DEFAULT 0 CHECK (cost_price >= 0),
    tax_profile_id UUID,
    track_stock BOOLEAN NOT NULL DEFAULT TRUE,
    is_active BOOLEAN NOT NULL DEFAULT TRUE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CHECK (product_type = 'stock' OR track_stock = FALSE)
);

CREATE INDEX ix_product_category_id ON product (category_id);
CREATE INDEX ix_product_active_name ON product (is_active, name);

CREATE TABLE product_unit (
    id UUID PRIMARY KEY,
    product_id UUID NOT NULL REFERENCES product(id) ON DELETE RESTRICT,
    unit_id UUID NOT NULL REFERENCES unit(id) ON DELETE RESTRICT,
    mapping_version INTEGER NOT NULL DEFAULT 1 CHECK (mapping_version > 0),
    conversion_factor NUMERIC(18,4) NOT NULL CHECK (conversion_factor > 0),
    can_purchase BOOLEAN NOT NULL DEFAULT FALSE,
    can_sell BOOLEAN NOT NULL DEFAULT FALSE,
    is_base_unit BOOLEAN NOT NULL DEFAULT FALSE,
    is_active BOOLEAN NOT NULL DEFAULT TRUE,
    sort_order SMALLINT NOT NULL DEFAULT 0,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (product_id, unit_id, mapping_version),
    CHECK (NOT is_base_unit OR conversion_factor = 1),
    CHECK (can_purchase OR can_sell OR is_base_unit)
);

CREATE UNIQUE INDEX ux_product_unit_one_active_mapping
    ON product_unit (product_id, unit_id)
    WHERE is_active = TRUE;
CREATE UNIQUE INDEX ux_product_unit_one_active_base
    ON product_unit (product_id)
    WHERE is_active = TRUE AND is_base_unit = TRUE;
CREATE INDEX ix_product_unit_unit_id ON product_unit (unit_id);

CREATE TABLE product_barcode (
    id UUID PRIMARY KEY,
    product_id UUID NOT NULL REFERENCES product(id) ON DELETE RESTRICT,
    barcode VARCHAR(100) NOT NULL UNIQUE,
    is_primary BOOLEAN NOT NULL DEFAULT FALSE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE UNIQUE INDEX ux_product_barcode_one_primary
    ON product_barcode (product_id)
    WHERE is_primary = TRUE;
CREATE INDEX ix_product_barcode_product_id ON product_barcode (product_id);

CREATE TABLE price_list (
    id UUID PRIMARY KEY,
    code VARCHAR(40) NOT NULL UNIQUE,
    name VARCHAR(120) NOT NULL,
    currency CHAR(3) NOT NULL DEFAULT 'THB',
    is_default BOOLEAN NOT NULL DEFAULT FALSE,
    is_active BOOLEAN NOT NULL DEFAULT TRUE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE UNIQUE INDEX ux_price_list_one_default
    ON price_list (is_default)
    WHERE is_default = TRUE;

INSERT INTO price_list (id, code, name, currency, is_default) VALUES
    ('00000000-0000-4000-8000-000000000301', 'RETAIL', 'Retail', 'THB', TRUE);

CREATE TABLE product_price (
    id UUID PRIMARY KEY,
    price_list_id UUID NOT NULL REFERENCES price_list(id) ON DELETE RESTRICT,
    product_unit_id UUID NOT NULL REFERENCES product_unit(id) ON DELETE RESTRICT,
    unit_price NUMERIC(18,4) NOT NULL CHECK (unit_price >= 0),
    valid_from TIMESTAMPTZ NOT NULL,
    valid_to TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CHECK (valid_to IS NULL OR valid_to > valid_from),
    UNIQUE (price_list_id, product_unit_id, valid_from)
);

CREATE INDEX ix_product_price_lookup
    ON product_price (price_list_id, product_unit_id, valid_from DESC);
