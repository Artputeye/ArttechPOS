# ArttechPOS Project Structure

> Project root: `D:\@Project\ArttechPOS`  
> Status: partially implemented; see plan.md for completed milestones and remaining work.
> Last updated: 2026-12-08

## 1. Repository Layout

The repository is organized as a small monorepo. The Rust backend is a modular monolith. The web frontend contains both POS and back-office routes. The local POS database and synchronization client are isolated from the central API implementation.

```text
ArttechPOS/
Γö£ΓöÇΓöÇ plan.md
Γö£ΓöÇΓöÇ struc.md
Γö£ΓöÇΓöÇ README.md
Γö£ΓöÇΓöÇ .gitignore
Γö£ΓöÇΓöÇ .env.example
Γö£ΓöÇΓöÇ docker-compose.yml
Γö£ΓöÇΓöÇ rust-toolchain.toml
Γöé
Γö£ΓöÇΓöÇ backend/
Γöé   Γö£ΓöÇΓöÇ Cargo.toml
Γöé   Γö£ΓöÇΓöÇ Cargo.lock
Γöé   Γö£ΓöÇΓöÇ migrations/
Γöé   Γö£ΓöÇΓöÇ src/
Γöé   Γöé   Γö£ΓöÇΓöÇ main.rs
Γöé   Γöé   Γö£ΓöÇΓöÇ lib.rs
Γöé   Γöé   Γö£ΓöÇΓöÇ app.rs
Γöé   Γöé   Γö£ΓöÇΓöÇ config/
Γöé   Γöé   Γö£ΓöÇΓöÇ database/
Γöé   Γöé   Γö£ΓöÇΓöÇ error/
Γöé   Γöé   Γö£ΓöÇΓöÇ middleware/
Γöé   Γöé   Γö£ΓöÇΓöÇ common/
Γöé   Γöé   ΓööΓöÇΓöÇ modules/
Γöé   Γöé       Γö£ΓöÇΓöÇ auth/
Γöé   Γöé       Γö£ΓöÇΓöÇ business/
Γöé   Γöé       Γö£ΓöÇΓöÇ users/
Γöé   Γöé       Γö£ΓöÇΓöÇ devices/
Γöé   Γöé       Γö£ΓöÇΓöÇ catalog/
Γöé   Γöé       Γö£ΓöÇΓöÇ inventory/
Γöé   Γöé       Γö£ΓöÇΓöÇ customers/
Γöé   Γöé       Γö£ΓöÇΓöÇ suppliers/
Γöé   Γöé       Γö£ΓöÇΓöÇ sales/
Γöé   Γöé       Γö£ΓöÇΓöÇ payments/
Γöé   Γöé       Γö£ΓöÇΓöÇ purchases/
Γöé   Γöé       Γö£ΓöÇΓöÇ tax/
Γöé   Γöé       Γö£ΓöÇΓöÇ sync/
Γöé   Γöé       Γö£ΓöÇΓöÇ reports/
Γöé   Γöé       ΓööΓöÇΓöÇ audit/
Γöé   ΓööΓöÇΓöÇ tests/
Γöé
Γö£ΓöÇΓöÇ frontend/
Γöé   Γö£ΓöÇΓöÇ package.json
Γöé   Γö£ΓöÇΓöÇ vite.config.ts
Γöé   Γö£ΓöÇΓöÇ tsconfig.json
Γöé   Γö£ΓöÇΓöÇ index.html
Γöé   Γö£ΓöÇΓöÇ public/
Γöé   ΓööΓöÇΓöÇ src/
Γöé       Γö£ΓöÇΓöÇ app/
Γöé       Γö£ΓöÇΓöÇ routes/
Γöé       Γö£ΓöÇΓöÇ layouts/
Γöé       Γö£ΓöÇΓöÇ components/
Γöé       Γö£ΓöÇΓöÇ features/
Γöé       Γöé   Γö£ΓöÇΓöÇ pos/
Γöé       Γöé   Γö£ΓöÇΓöÇ dashboard/
Γöé       Γöé   Γö£ΓöÇΓöÇ products/
Γöé       Γöé   Γö£ΓöÇΓöÇ inventory/
Γöé       Γöé   Γö£ΓöÇΓöÇ customers/
Γöé       Γöé   Γö£ΓöÇΓöÇ suppliers/
Γöé       Γöé   Γö£ΓöÇΓöÇ sales/
Γöé       Γöé   Γö£ΓöÇΓöÇ purchases/
Γöé       Γöé   Γö£ΓöÇΓöÇ tax/
Γöé       Γöé   Γö£ΓöÇΓöÇ reports/
Γöé       Γöé   Γö£ΓöÇΓöÇ users/
Γöé       Γöé   ΓööΓöÇΓöÇ settings/
Γöé       Γö£ΓöÇΓöÇ services/
Γöé       Γöé   Γö£ΓöÇΓöÇ api/
Γöé       Γöé   ΓööΓöÇΓöÇ sync/
Γöé       Γö£ΓöÇΓöÇ local-db/
Γöé       Γö£ΓöÇΓöÇ state/
Γöé       Γö£ΓöÇΓöÇ hooks/
Γöé       Γö£ΓöÇΓöÇ types/
Γöé       Γö£ΓöÇΓöÇ utils/
Γöé       ΓööΓöÇΓöÇ styles/
Γöé
Γö£ΓöÇΓöÇ docs/
Γöé   Γö£ΓöÇΓöÇ architecture/
Γöé   Γö£ΓöÇΓöÇ decisions/
Γöé   Γö£ΓöÇΓöÇ database/
Γöé   Γö£ΓöÇΓöÇ api/
Γöé   Γö£ΓöÇΓöÇ tax/
Γöé   Γö£ΓöÇΓöÇ sync/
Γöé   ΓööΓöÇΓöÇ operations/
Γöé
Γö£ΓöÇΓöÇ scripts/
ΓööΓöÇΓöÇ docker/
    Γö£ΓöÇΓöÇ postgres/
    ΓööΓöÇΓöÇ backend/
```

## 2. Backend Responsibilities

### Root files

- `main.rs`: process entry point; initialize tracing/configuration and start the HTTP server.
- `lib.rs`: expose application modules for integration tests.
- `app.rs`: construct Axum router, shared application state, and route composition.
- `config/`: typed environment configuration and validation.
- `database/`: PostgreSQL pool, transaction helpers, and database initialization.
- `error/`: consistent domain/application/API error mapping.
- `middleware/`: authentication, authorization, request IDs, tracing, and request limits.
- `common/`: shared primitives only; avoid turning it into a dependency dumping ground.

### Module convention

Each business module owns its domain-specific logic. Use only the subfolders needed by that module:

```text
modules/<module>/
Γö£ΓöÇΓöÇ mod.rs
Γö£ΓöÇΓöÇ routes.rs       # HTTP endpoints and request/response mapping
Γö£ΓöÇΓöÇ dto.rs          # API input/output types
Γö£ΓöÇΓöÇ models.rs       # database/domain representations where appropriate
Γö£ΓöÇΓöÇ repository.rs   # SQLx queries
Γö£ΓöÇΓöÇ service.rs      # use cases and transaction orchestration
ΓööΓöÇΓöÇ tests.rs        # focused module tests (or use backend/tests)
```

Module responsibilities:

| Module | Responsibility |
|---|---|
| auth | Login, logout, refresh tokens, password verification |
| business | Single business profile, tax identity, single branch profile |
| users | User lifecycle, roles, permissions |
| devices | POS registration, device status, revocation |
| catalog | Categories, units, products, barcodes, prices |
| inventory | Shared stock balance, receipts, adjustments, stock movement ledger |
| customers | Customer records and billing details |
| suppliers | Supplier records |
| sales | Checkout, sale lifecycle, discounts, returns, voids |
| payments | Payment methods, tenders, allocations, refunds |
| purchases | Purchase documents and received stock |
| tax | Tax configuration, calculation snapshots, tax documents, tax reports |
| sync | Device event ingestion, idempotency, cursor, acknowledgements |
| reports | Sales and inventory summaries; tax reports are owned with tax domain logic |
| audit | Append-only audit events and authorized queries |

### Backend dependency rules

- Routes call services; routes do not contain business rules or raw SQL.
- Services coordinate domain rules and database transactions.
- Repositories own SQL queries and persistence mapping.
- A module must not reach into another module's repository directly. Expose a service/interface or shared application use case instead.
- Keep tax calculation in the tax domain/service, not duplicated across sales routes and frontend code.
- Frontend totals are for display; the backend validates/recalculates authoritative online totals.
- Use SQLx compile-time query checking where practical, with a documented development workflow for preparing the database.

## 3. Frontend Responsibilities

- `app/`: application providers, router setup, global initialization.
- `routes/`: route-level composition and access boundaries.
- `layouts/`: POS shell and back-office shell.
- `components/`: reusable UI components without business-specific persistence.
- `features/`: feature-owned screens, components, hooks, and validation.
- `services/api/`: typed API client and authentication handling.
- `services/sync/`: sync coordinator, retry policy, and connectivity state.
- `local-db/`: IndexedDB adapter, schema migrations, and local repositories.
- `state/`: shared UI/session state; durable business data belongs in local-db or API.
- `types/`: shared frontend types generated from or aligned with OpenAPI.
- `utils/`: formatting, date, money, and non-domain helpers.
- `styles/`: Tailwind entry point and global styles.

For a browser-based POS, use IndexedDB through a typed local-data adapter with schema versioning and transaction boundaries. A completed offline sale and its sync-outbox event must be committed atomically. Do not rely on a native SQLite file from a standard browser tab.

## 4. Database Organization

### Central PostgreSQL migrations

Use sequential SQLx migrations under `backend/migrations/`, for example:

```text
backend/migrations/
Γö£ΓöÇΓöÇ 0001_create_business_and_branch.sql
Γö£ΓöÇΓöÇ 0002_create_identity_and_access.sql
Γö£ΓöÇΓöÇ 0003_create_devices.sql
Γö£ΓöÇΓöÇ 0004_create_catalog.sql
Γö£ΓöÇΓöÇ 0005_create_inventory.sql
Γö£ΓöÇΓöÇ 0006_create_parties.sql
Γö£ΓöÇΓöÇ 0007_create_sales_and_payments.sql
Γö£ΓöÇΓöÇ 0008_create_purchases.sql
Γö£ΓöÇΓöÇ 0009_create_tax_configuration.sql
Γö£ΓöÇΓöÇ 0010_create_tax_documents.sql
Γö£ΓöÇΓöÇ 0011_create_sync_and_idempotency.sql
ΓööΓöÇΓöÇ 0012_create_audit_and_sequences.sql
```

Migration names are proposals; split or reorder them as dependencies become clear. Never edit a migration already applied to a shared/production database; add a new migration.

### PostgreSQL table map

| Domain | Tables | Notes |
|---|---|---|
| Business | `business_profile`, `branch_profile` | One active business and one branch in v1 |
| Identity | `users`, `roles`, `permissions`, `user_roles`, `role_permissions`, `refresh_tokens` | Enforce permissions server-side |
| Devices | `pos_devices`, `device_sessions` | Device UUID, registration, revocation |
| Catalogue | `categories`, `units`, `products`, `product_barcodes`, `price_lists`, `product_prices` | Product and price history rules |
| Inventory | `stock_balances`, `stock_movements`, `stock_receipts`, `stock_receipt_items`, `stock_adjustments`, `stock_adjustment_items` | One shared stock pool; movements are ledger records |
| Parties | `customers`, `suppliers` | Store tax/billing data as needed |
| Sales | `sales`, `sale_items`, `sale_discounts`, `sales_returns`, `sales_return_items` | Preserve sold product/price/tax snapshots |
| Payments | `payment_methods`, `payments`, `payment_allocations` | Support multiple tenders and partial payments if approved |
| Purchasing | `purchases`, `purchase_items`, `purchase_payments` | Purchase and stock receipt relationship |
| Tax | `tax_rates`, `tax_profiles`, `tax_documents`, `tax_document_items`, `tax_summaries`, `withholding_tax_records` | Issued document snapshots and reportable tax values |
| Sync | `sync_devices`, `sync_inbox`, `sync_cursors` | Local outbox exists in each device database |
| Audit | `audit_logs`, `document_sequences` | Trace sensitive actions and controlled numbering |

### Key relationships

- One business profile has one branch profile in v1.
- One branch has POS devices and one shared inventory pool.
- Products belong to categories and units; barcodes map to products.
- Stock movements reference a product and movement source; stock balance is a maintained projection of the ledger.
- A sale has one or more sale items and one or more payment records/allocations.
- Sale items retain product description, SKU/barcode, unit, quantity, unit price, discount, tax category/rate, taxable amount, and tax amount as snapshots.
- A tax document references its source sale or purchase and stores seller/buyer/document/item snapshots.
- A return references original sale items and creates compensating stock/payment/tax records according to the return workflow.
- Sync inbox has a unique event UUID to guarantee idempotent processing.

## 5. Browser-local IndexedDB Database

Each browser-based POS installation owns its own IndexedDB database. Suggested local table groups:

- `local_settings` ΓÇö device configuration and last successful sync metadata.
- `cached_products`, `cached_categories`, `cached_units`, `cached_prices`, `cached_tax_profiles` ΓÇö downloaded reference data.
- `local_sales`, `local_sale_items`, `local_payments` ΓÇö durable local checkout records.
- `local_outbox` ΓÇö pending events to upload.
- `local_inbox` ΓÇö downloaded event IDs or acknowledgements where useful.
- `local_document_status` ΓÇö local/server document state and assigned document numbers.
- `local_sync_errors` ΓÇö actionable sync failure details.

IndexedDB schema must include migration/version tracking. Keep device-local records addressable by UUID. Never use a local autoincrement integer as a cross-device identity.

## 6. ERD Overview

```mermaid
erDiagram
    BUSINESS_PROFILE ||--|| BRANCH_PROFILE : configures
    BRANCH_PROFILE ||--o{ POS_DEVICES : registers
    USERS ||--o{ SALES : creates
    CUSTOMERS o|--o{ SALES : buys
    CATEGORIES ||--o{ PRODUCTS : groups
    UNITS ||--o{ PRODUCTS : measures
    PRODUCTS ||--o{ PRODUCT_BARCODES : identifies
    PRODUCTS ||--o{ STOCK_MOVEMENTS : changes
    PRODUCTS ||--o| STOCK_BALANCES : summarizes
    SALES ||--|{ SALE_ITEMS : contains
    SALES ||--o{ PAYMENTS : paid_by
    SALES ||--o{ SALES_RETURNS : may_return
    SALES ||--o| TAX_DOCUMENTS : documented_by
    TAX_DOCUMENTS ||--|{ TAX_DOCUMENT_ITEMS : contains
    POS_DEVICES ||--o{ SYNC_INBOX : submits
    USERS ||--o{ AUDIT_LOGS : performs
```

This is a conceptual ERD. The detailed physical schema, exact nullability, indexes, check constraints, and tax-document subtypes must be specified and reviewed before creating migrations.

## 7. Naming and Data Conventions

- Table and column names: lowercase snake_case, plural or singular consistently (choose singular table names for the first migration set and keep it consistent).
- Primary keys: UUID.
- Foreign keys: `<referenced_entity>_id`.
- Boolean fields: `is_...` or `has_...`.
- Lifecycle fields: `status`, `created_at`, `updated_at`; add `created_by` / `updated_by` when audit needs justify them.
- Money: PostgreSQL `NUMERIC`, never `REAL` / `DOUBLE PRECISION`.
- Date/time: `TIMESTAMPTZ` in UTC; business date calculated using `Asia/Bangkok`.
- Currency: ISO currency code, initially THB.
- Tax rate: store a decimal rate and the applied rate snapshot; document the chosen representation in schema comments.
- Avoid reserved SQL words for identifiers.
- Add indexes for foreign keys, lookup keys (SKU/barcode), document numbers, status/date report filters, and sync event IDs.

## 8. Document State and Immutability

- Draft documents may be edited according to permissions.
- Posted/issued documents are immutable.
- Corrections use explicit void, return, credit-note, or debit-note workflows as legally applicable.
- Record who performed the action, when it occurred, why it occurred, and which original document it references.
- Do not delete issued tax documents or payment records.
- Number allocation and document issue transactions must be atomic on the server.

## 9. Decisions Still Required Before Implementation

1. Confirm target POS runtime: browser/PWA only, desktop wrapper (for example Tauri), or both. This determines IndexedDB transaction boundaries and any optional desktop integration.
2. Confirm payment methods required for first release (cash, bank transfer, QR payment, card, or other).
3. Confirm whether negative stock is permitted, especially for offline sales.
4. Confirm product unit/decimal quantity requirements.
5. Confirm which Thai tax documents and withholding-tax workflows the business actually needs; validate statutory requirements before release.

## 10. Document Maintenance

- Update `plan.md` when phase status, scope, risks, or milestones change.
- Update this file when folders, module ownership, database boundaries, or naming conventions change.
- Keep significant architectural changes as short Architecture Decision Records under `docs/decisions/`.
- Do not mark a phase Done until its acceptance criteria and relevant tests pass.


## Backend identity and access modules

- backend/src/app/auth.rs: login, refresh, logout, current-user endpoint, self-service password change, Manager-assisted password reset, JWT with per-user auth_version validation and Argon2id helpers.
- backend/src/app/authz.rs: database-backed permission enforcement helper; privileged permissions are denied while password_reset_required is set.
- backend/src/app/login_rate_limit.rs: PostgreSQL-backed account/IP login throttling with hashed bucket keys and stale-bucket pruning.
- backend/src/app/client_ip.rs: trusted reverse-proxy client-IP resolution for login throttling; X-Forwarded-For is honored only from configured IP/CIDR allowlisted peers.
- backend/src/bin/bootstrap_manager.rs: one-time initial Manager account provisioning.
- backend/migrations/20261207000100_harden_refresh_sessions.sql: refresh-session family metadata.
- backend/migrations/20261207000200_add_login_rate_limiting.sql: persistent hashed login rate-limit buckets.
- backend/migrations/20261207000300_add_password_management.sql: forced password-reset state and Manager reset permission.
- backend/migrations/20261207000400_add_auth_version.sql: per-user access-token version for immediate invalidation.

## Implemented foundations

- frontend/: React 19, TypeScript, Vite, Tailwind CSS 4, i18next/react-i18next, English/Thai resources, locale formatters, login shell and HttpOnly-cookie authentication client.
- backend/: Rust workspace with Axum API, config, health endpoints, SQLx migration runner, and PostgreSQL migrations.
- docs/decisions/: accepted architecture decisions; docs/diagnostics/: Serena background command and MCP diagnostics.
- scripts/database/: isolated database migration and authentication validation helpers.

## Authentication integration test layout

- backend/src/app/integration_tests.rs: PostgreSQL-backed API tests for login, password change, Manager reset, forced-reset permission gating, current-user access, RBAC, refresh-token rotation/reuse, logout, and Origin/Host validation.
- backend/src/app/client_ip.rs: unit tests for trusted/untrusted peers, IPv4/IPv6 CIDRs, multi-proxy chains, spoofed prefixes, malformed/oversized headers, and ignored RFC Forwarded headers.
- scripts/database/run-auth-integration-tests.ps1: loads the local app connection settings but rewrites the database path to the explicitly allow-listed arttechpos_migration_clean_test; refuses non-local PostgreSQL hosts.
- Test fixtures use unique temporary usernames and are removed after each run. No production Manager account is created.

## Frontend Browser E2E Tests

- `frontend/playwright.config.ts`: Chromium configuration and managed Vite development server.
- `frontend/e2e/auth.spec.ts`: browser coverage for language switching, rejected credentials, login, forced password reset/change, HttpOnly refresh-cookie persistence, session restoration after reload, and logout.
- `frontend/scripts/run-playwright-e2e.mjs`: captures complete stdout/stderr and JSON results under `frontend/test-results/`, then prints a concise test summary while preserving the Playwright exit code.
- Run from frontend/ with npm run test:e2e. Install the browser once with npx playwright install chromium.
- Browser tests mock the auth API; PostgreSQL-backed API behavior is covered separately by Rust integration tests.


## User administration

- backend/src/app/users.rs: Manager-protected staff listing, account creation, status changes, and single-role assignment.
- frontend/src/features/users/: staff account administration API client and Manager-facing React view.
- Migration 20261207000500_add_user_administration_permissions.sql adds users.read, users.create, users.update, and users.roles.assign to the Manager role.
- Account create/status/role operations write audit records. Status and role changes revoke refresh sessions and increment auth_version. Last-active-Manager and self-deactivation safeguards are enforced by the API.

## Business and branch setup

- backend/src/app/business.rs: Manager-protected read/save endpoint for the active business profile and single active branch.
- frontend/src/features/business/: business setup API client and English/Thai React settings form.
- Migration 20261207000600_add_business_profile_permissions.sql adds business.read and business.update to the Manager role.
- GET/PUT /api/v1/business loads and saves both records. First-time setup is atomic; updates preserve entity UUIDs.
- Every save writes before/after JSON snapshots to the immutable audit log for business_profile and branch_profile.
- Thai tax ID input is normalized to 13 digits; THB remains the base currency. VAT rates and tax calculation policy belong to the Tax Configuration module.

## Catalogue & Inventory module (core management and stock posting implemented)
- backend/src/app/catalogue.rs: category/unit/product read and Manager write endpoints under /api/v1/catalogue, including product-specific unit mapping reads.
- backend/src/app/inventory.rs: stock balance/movement reads and atomic receipt/adjustment posting under /api/v1/inventory.
- frontend/src/features/catalogue/: catalogue API client and English/Thai category, unit and product creation/list screen.
- frontend/src/features/inventory/: inventory API client and English/Thai receiving, adjustment, balance and movement screen.
- Migration 20261208000100 adds catalogue/inventory permissions; 20261208000200 adds receipt documents and unit-conversion snapshots; 20261208000300 makes posted adjustment documents immutable.
- Stock receipts and adjustments are posted in one database transaction with balance updates, append-only movement rows and audit records. Manager posts; Cashier reads.
- The initial UI posts one product line per document. The API accepts up to 100 distinct products per receipt/adjustment document.
- Unit conversion is product-specific and direct to the base unit. Quantities are never rounded silently; posted snapshots preserve entered and base-unit values.
## Current implemented POS sales module

- Backend route module: backend/src/app/sales.rs, mounted at /api/v1/sales.
- Routes: GET /products, GET /recent, and POST /checkout.
- Frontend feature: frontend/src/features/sales/ (api.ts, SalesTerminal.tsx), rendered for users with sales.read.
- Migration: backend/migrations/20261208000400_create_pos_sales.sql.
- Checkout posts sale header, immutable line snapshots, split payment rows, stock movements and audit data atomically.
- POS quantity input min/step values follow the selected product unit precision so valid integer quantities pass native browser validation.
- Offline checkout, discounts and VAT calculation are not implemented yet. Receipt detail/printing and Manager void/refund are implemented as immutable compensating records.
## Tax Configuration baseline

- Migration 20261208000500_add_non_vat_tax_baseline.sql creates an append-only, versioned tax_configuration history.
- The initial version records vat_registration_status=not_registered and tax_calculation_mode=not_applicable, based on the business owner's explicit confirmation.
- POS checkout snapshots the latest effective tax-registration status into pos_sale.tax_status; current sales are non-VAT and no VAT is calculated. Checkout is blocked if business_profile.vat_registered conflicts with the tax configuration or if VAT is registered before the VAT engine is implemented.
- Future VAT registration must be represented by a new effective-dated configuration version. Existing sale snapshots and posted sale rows remain immutable.
- Receipt retrieval/printing, Manager tax-configuration administration, and returns/voids are implemented in the later sections below; VAT calculation and legally reviewed VAT documents remain pending.

## POS receipt, return and tax administration (migrations 015-016)

- backend/src/app/sales_adjustments.rs adds GET /api/v1/sales/{sale_id}, POST /{sale_id}/void, and POST /{sale_id}/refund, merged into the sales router.
- Receipt detail includes immutable business/branch/cashier snapshots captured at checkout, line snapshots, original tenders and adjustment history. Pre-snapshot sales return nullable identity fields and are not backfilled from today's profile.
- The print view is explicitly a receipt, not a VAT tax invoice. It includes the non-VAT notice and hides the rest of the application when printing.
- pos_sale, pos_sale_item, and original payment rows remain immutable. pos_sale_adjustment, adjustment items and refund payments are append-only; recent sale status is derived from this ledger.
- Manager-only sales.refund controls full void and partial/full item returns. Idempotency keys, unique line inputs, remaining-quantity checks and entered/base precision snapshots prevent duplicate or invalid returns. Tracked stock is restored by positive reversal movements.
- backend/src/app/tax.rs exposes GET /api/v1/tax/current and POST /api/v1/tax/, guarded by Manager-only tax.manage. Each change creates a new immutable version, updates business_profile.vat_registered and appends an audit record atomically. Changes take effect immediately; backdated/scheduled changes are rejected.
- When VAT registration is switched to registered, checkout is blocked until the VAT calculation and compliant tax-document workflow is implemented. The current baseline remains not_registered / not_applicable.
- Migration 20261208000600 adds receipt identity snapshots, immutable adjustment/refund tables and Manager permissions; migration 20261208000700 adds sale-line unit precision snapshots for exact returns.

## Hybrid offline and sync foundation (migrations 017-019)

- Frontend local persistence: frontend/src/offline/db.ts uses Dexie/IndexedDB stores for user-scoped catalogue entries, offline sale records, outbox events and metadata.
- Signed snapshot refresh atomically replaces the user's cache and stores the signed claims. Cache keys use the compound user_id + product_unit_id key, preventing cross-account overwrites. The client uses the server-issued 24-hour expiry and rejects detected local clock rollback; the server remains the authority.
- queueOfflineSale commits the local sale record and its outbox event in one IndexedDB transaction. A sync coordinator and acknowledgement/reconciliation flow are not yet enabled.
- The PWA manifest is frontend/public/manifest.webmanifest. frontend/public/sw.js caches only the app shell/static assets and bypasses /api and /health; registration is production-only.
- Backend sync route: POST /api/v1/sync/sales reuses the authenticated online checkout handler. It does not accept offline price snapshots; server-side current prices and stock remain authoritative.
- Migration 20261208000800 adds nullable pos_sale.request_hash. New checkout requests store a SHA-256 fingerprint of the normalized payload; reusing an idempotency key with a different payload returns HTTP 409. Legacy rows may retain NULL for backward compatibility.
- Signed catalogue snapshots and device enrollment/revocation are implemented in migrations 018-019; offline checkout remains disabled pending secure offline reauthentication, server-side snapshot verification during sale ingestion, acknowledgements and reconciliation. Offline negative-stock override additionally requires a signed, expiring Manager grant bound to the enrolled device.
- ADR: docs/decisions/0008-offline-pos-freshness-and-sync-safety.md.

- Migration 20261208000900 extends pos_device with assigned staff and P-256 public-key coordinates, adds one-time challenges and snapshot issue hashes, and grants Manager device-management plus Manager/Cashier snapshot-issue permissions. Migration 20261208001000 hardens the public-key coordinate constraint.
- Manager can enroll/revoke devices, assign each to an active staff account, and list all devices. A maximum of five active devices is allowed per staff account. Revocation is audited.
- The browser generates a non-extractable P-256 private key and stores the CryptoKey in IndexedDB; only public x/y coordinates are sent to the server. A 32-byte random challenge expires in two minutes and can be consumed once.
- POST /api/v1/offline/snapshots issues a server-HMAC-signed snapshot containing user ID, device ID, issue/expiry timestamps, sellable product/unit mappings, prices, stock and precision snapshots. Expiry is exactly 24 hours. The HMAC key is domain-separated from AUTH_JWT_SECRET; rotating the JWT secret invalidates outstanding snapshots. Device, challenge and snapshot responses use Cache-Control: no-store.
- POST /api/v1/offline/snapshots/verify is an authenticated online verification endpoint. It checks the HMAC, exact JSON payload SHA-256 against offline_snapshot_issue, server issue/expiry timestamps, user/device binding and current device revocation status. OfflineSnapshotPanel must receive a valid response before persisting a new snapshot.
- This verification route is a validation primitive only; future offline sale ingestion must call the same verification logic inside its transaction. It does not enable offline checkout or replace cashier reauthentication.
- PostgreSQL integration validation for offline snapshots runs against the separate disposable database arttechpos_offline_verify_test. Its creation, migration and integration-test helpers are in scripts/diagnostics; do not reset arttechpos_migration_clean_test, which may contain existing fixtures.

## Offline cashier passkey enrollment

- backend/src/app/offline_passkeys.rs: authenticated WebAuthn registration, credential listing and revocation endpoints.
- backend/migrations/20261208001100_add_offline_passkey_credentials.sql: server-side ceremony and verified credential storage.
- frontend/src/offline/passkey.ts: browser WebAuthn registration adapter.
- frontend/src/features/offline/OfflineSnapshotPanel.tsx: cashier passkey enrollment entry point.
- docs/decisions/0009-offline-cashier-reauthentication.md: security boundary and pending offline-verification work.


## Local Server + LAN client architecture (ADR 0012)

- One server computer runs PostgreSQL, the Rust/Axum API, and the production React web app.
- Other POS terminals access the same-origin web app through the server's reserved LAN IP.
- Normal checkout is online-to-local-server: browser -> API -> PostgreSQL. The internet is not required while LAN/server are available.
- Username/Password login, HttpOnly refresh cookie, in-memory access token, and backend RBAC remain the only normal authentication flow.
- PostgreSQL must not be exposed to LAN clients. Only the web application endpoint is opened through the host firewall.
- `frontend/vite.config.ts` exposes the development server on `0.0.0.0:5173` and proxies `/api` and `/health` to the backend.
- Offline device/passkey/grant/sync modules are retained as dormant historical code for now; they are not part of the active POS workspace.


## Docker deployment layout

- Dockerfile: multi-stage build for frontend assets, Rust binaries, and the combined runtime image.
- .dockerignore: excludes local secrets, dependency caches, build output, and diagnostics from the image context.
- deploy/docker/compose.yaml: PostgreSQL 18 persistent database, same-origin ArttechPOS app, and explicit one-shot migration service.
- deploy/docker/production.env.example: production-only configuration template; copy to the ignored production.env before use.
- deploy/docker/backup.sh and restore.sh: PostgreSQL custom-format backup and confirmation-gated restore helpers.
- docker-compose.yml at repository root remains a local-development database-only stack; production deployment uses deploy/docker/compose.yaml.
