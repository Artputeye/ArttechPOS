-- One-time SQLx baseline for the already-migrated local test database.
-- Intentionally refuses any database other than arttechpos_migration_test.
BEGIN;

DO $baseline_guard$
DECLARE
    table_count BIGINT;
BEGIN
    IF current_database() <> 'arttechpos_migration_test' THEN
        RAISE EXCEPTION 'Refusing to baseline unexpected database: %', current_database();
    END IF;

    SELECT count(*)
      INTO table_count
      FROM information_schema.tables
     WHERE table_schema = 'public'
       AND table_type = 'BASE TABLE';

    IF table_count <> 21 THEN
        RAISE EXCEPTION 'Expected 21 existing public tables before baseline; found %', table_count;
    END IF;

    IF to_regclass('public._sqlx_migrations') IS NOT NULL THEN
        RAISE EXCEPTION 'SQLx migration ledger already exists; refusing to overwrite or append baseline';
    END IF;
END
$baseline_guard$;

CREATE TABLE _sqlx_migrations (
    version BIGINT PRIMARY KEY,
    description TEXT NOT NULL,
    installed_on TIMESTAMPTZ NOT NULL DEFAULT now(),
    success BOOLEAN NOT NULL,
    checksum BYTEA NOT NULL,
    execution_time BIGINT NOT NULL
);

INSERT INTO _sqlx_migrations (version, description, success, checksum, execution_time)
VALUES
    (20261204000100, 'create business identity and devices', TRUE,
     decode('78296f18e2248fcc3284b97d33a765039343c00476354b7206d0f8719c697aa4a45e030fa53c1f679ef8291414a84f0b', 'hex'), 0),
    (20261204000200, 'create catalogue', TRUE,
     decode('b8047fc62d5108168944422654cf8d6304b167be8938aaa4c2d42a3d26c67cffe9334745fea254b9bd9c48b3b8206b26', 'hex'), 0),
    (20261204000300, 'create inventory', TRUE,
     decode('8fa67ac66b7cd0cefb630f1d22c450e8dafbc0fbd4be2741322721480272569479277fce710965d0449d6676f8c45586', 'hex'), 0);

COMMIT;
