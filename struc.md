# ArttechPOS Project Structure

> Project root: `D:\@Project\ArttechPOS`  
> Status: proposed structure; directories and source files are to be created incrementally during implementation.  
> Last updated: 2026-12-04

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
- `local-db/`: SQLite adapter, schema migrations, and local repositories.
- `state/`: shared UI/session state; durable business data belongs in local-db or API.
- `types/`: shared frontend types generated from or aligned with OpenAPI.
- `utils/`: formatting, date, money, and non-domain helpers.
- `styles/`: Tailwind entry point and global styles.

For a browser-based POS, choose and verify the SQLite technology/runtime before implementation. The chosen approach must support durable local storage, schema migrations, and transactions in the target deployment environment. Do not assume a normal browser tab can access a native SQLite file without an appropriate runtime or adapter.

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

## 5. Local SQLite Database

Each POS installation owns its own local SQLite database. Suggested local table groups:

- `local_settings` ΓÇö device configuration and last successful sync metadata.
- `cached_products`, `cached_categories`, `cached_units`, `cached_prices`, `cached_tax_profiles` ΓÇö downloaded reference data.
- `local_sales`, `local_sale_items`, `local_payments` ΓÇö durable local checkout records.
- `local_outbox` ΓÇö pending events to upload.
- `local_inbox` ΓÇö downloaded event IDs or acknowledgements where useful.
- `local_document_status` ΓÇö local/server document state and assigned document numbers.
- `local_sync_errors` ΓÇö actionable sync failure details.

Local schema must include migration/version tracking. Keep device-local records addressable by UUID. Never use a local autoincrement integer as a cross-device identity.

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

1. Confirm target POS runtime: browser/PWA only, desktop wrapper (for example Tauri), or both. This determines the SQLite implementation and device integration.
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

- backend/src/app/auth.rs: login, refresh, logout, current-user endpoint, JWT and password helpers.
- backend/src/app/authz.rs: database-backed permission enforcement helper.
- backend/src/bin/bootstrap_manager.rs: one-time initial Manager account provisioning.
- backend/migrations/20261207000100_harden_refresh_sessions.sql: refresh-session family metadata.

## Implemented foundations

- frontend/: React 19, TypeScript, Vite, Tailwind CSS 4, i18next/react-i18next, English/Thai resources and locale formatters.
- backend/: Rust workspace with Axum API, config, health endpoints, SQLx migration runner, and PostgreSQL migrations.
- docs/decisions/: accepted architecture decisions; docs/diagnostics/: Serena background command and MCP diagnostics.
- scripts/database/: isolated database migration and authentication validation helpers.
