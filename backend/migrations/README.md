# SQLx migrations

SQL files in this directory are the source of truth for PostgreSQL schema changes. Apply migrations through the dedicated SQLx runner:

```powershell
cargo run --manifest-path backend/Cargo.toml --bin migrate
```

The runner reads DATABASE_URL and uses the application migration role. It deliberately does not use SERENA_POSTGRES_SUPERUSER_URL. Database creation and role administration are separate privileged operations.

## Migration history

1. 20261204000100_create_business_identity_and_devices.sql — business identity, branch, users, roles, permissions, refresh tokens, POS devices and append-only audit log.
2. 20261204000200_create_catalogue.sql — categories, configurable units, products, product-unit conversions, barcodes and price lists.
3. 20261204000300_create_inventory.sql — shared stock balances, append-only stock movements and stock adjustments.
4. 20261207000100_harden_refresh_sessions.sql — refresh token family metadata and indexes for rotation/revocation.

## Local validation record

- The original three migrations were applied to arttechpos_migration_test and baselined into SQLx's ledger after verifying the schema.
- On 2026-12-07, a separate empty database named arttechpos_migration_clean_test was created with owner arttechpos.
- All three original migrations were applied from empty state by the application role, then a second run completed as a no-op.
- Verification reported 3/3 successful SQLx ledger rows, 21 application tables, 8 seeded units, 2 roles, 1 permission, 1 retail price list and 2 immutable-history triggers.
- The clean test database is disposable and local. No production database was modified.

## Authentication and session migration

Migration 20261207000100_harden_refresh_sessions.sql adds a refresh-token family identifier and indexes used by session rotation. Existing rows (if any) are assigned independent families.

Authentication API endpoints:
- POST /api/v1/auth/login
- POST /api/v1/auth/refresh
- POST /api/v1/auth/logout
- GET /api/v1/auth/me

Set AUTH_JWT_SECRET in the ignored local .env file before starting the API.
