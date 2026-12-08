-- Establish the explicitly confirmed non-VAT tax baseline.
-- Configuration rows are append-only; future VAT changes add a higher version.
CREATE TABLE tax_configuration (
    id UUID PRIMARY KEY,
    version BIGINT NOT NULL UNIQUE CHECK (version > 0),
    vat_registration_status VARCHAR(30) NOT NULL
        CHECK (vat_registration_status IN ('not_registered', 'registered')),
    tax_calculation_mode VARCHAR(30) NOT NULL
        CHECK (tax_calculation_mode IN ('not_applicable', 'vat_inclusive', 'vat_exclusive')),
    effective_at TIMESTAMPTZ NOT NULL,
    reason TEXT NOT NULL CHECK (length(trim(reason)) BETWEEN 10 AND 500),
    created_by UUID REFERENCES app_user(id) ON DELETE RESTRICT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CHECK (
      (vat_registration_status = 'not_registered' AND tax_calculation_mode = 'not_applicable')
      OR
      (vat_registration_status = 'registered' AND tax_calculation_mode IN ('vat_inclusive', 'vat_exclusive'))
    )
);
CREATE TRIGGER trg_tax_configuration_immutable
BEFORE UPDATE OR DELETE ON tax_configuration
FOR EACH ROW EXECUTE FUNCTION reject_immutable_mutation();

INSERT INTO tax_configuration (
    id, version, vat_registration_status, tax_calculation_mode,
    effective_at, reason, created_by
) VALUES (
    '00000000-0000-4000-8000-000000000201',
    1, 'not_registered', 'not_applicable',
    NOW(),
    'Initial tax configuration based on the business owner confirmation that the business is not VAT registered.',
    NULL
);

COMMENT ON TABLE tax_configuration IS
'Append-only, versioned tax configuration. Future VAT registration requires a new reviewed configuration; historical sales retain their tax_status snapshot.';
COMMENT ON COLUMN pos_sale.tax_status IS
'Immutable tax treatment snapshot at checkout. not_registered means no VAT was charged and the receipt is not a tax invoice.';
