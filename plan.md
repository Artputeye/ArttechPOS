# ArttechPOS Project Plan

> Project root: `D:\@Project\ArttechPOS`  
> Document purpose: source of truth for scope, architecture decisions, milestones, and implementation progress.  
> Last updated: 2026-12-04  
> Overall status: **Planning** ΓÇö no application source code or database migrations have been created yet.

## 1. Product Goal

Build a reliable Point of Sale (POS) system for one business and one branch. The POS must continue recording sales during an internet outage and synchronize safely with the central server when connectivity returns. The system must support Thai tax documents and tax reports, while keeping general-ledger accounting outside the initial scope.

## 2. Confirmed Decisions

| Area | Decision |
|---|---|
| Product | ArttechPOS |
| Business model | Single business |
| Branches | One branch |
| Inventory | Simple shared stock; no multi-warehouse in v1 |
| Operating mode | Hybrid online/offline |
| Tax scope | Full tax-document and tax-report workflow |
| Accounting scope | Tax reports; no General Ledger in v1 |
| Backend | Rust, Axum, Tokio |
| Central database | PostgreSQL |
| POS local database | SQLite per POS device |
| Frontend | React, TypeScript, Vite |
| UI styling | Tailwind CSS |
| Database access | SQLx with checked migrations |
| API specification | OpenAPI via Utoipa |
| Authentication | Access token + refresh token; role/permission authorization |
| Deployment | Docker Compose for development and initial self-hosted deployment |

### Architectural direction

Use a **Modular Monolith** for the Rust API, with clear module boundaries and one deployable backend. Use a **Local-first Hybrid POS**: each POS device commits sales to its local SQLite database first, then synchronizes to PostgreSQL through authenticated APIs.

The single-branch/single-stock design should avoid unnecessary branch and warehouse workflows in v1. Keep a business profile and branch identity in configuration and relevant records so future expansion does not require redesigning every transaction.

## 3. Scope

### In scope for v1

- Business profile and tax registration information.
- One branch and one shared stock balance.
- User accounts, roles, permissions, and POS device registration.
- Product catalogue, categories, units, barcodes, and prices.
- Stock receipts, adjustments, and immutable stock movement history.
- POS cart, checkout, sales, payments, void/return workflow.
- Customers and suppliers.
- Local SQLite persistence and offline sales queue.
- Idempotent synchronization between POS devices and central API.
- VAT configuration, tax-inclusive/exclusive pricing, tax calculation snapshots.
- Receipts, abbreviated tax invoices, full tax invoices, credit notes, and debit notes as applicable to the business workflow.
- Purchase tax and sales tax records and reports.
- Audit trail, backup/restore, automated tests, and deployment documentation.

### Explicitly out of scope for v1

- Multiple businesses / SaaS multi-tenancy.
- Multiple branches.
- Multiple warehouses and inter-warehouse transfers.
- Full General Ledger, chart of accounts, journal entries, trial balance, and financial statements.
- Direct payment-gateway integrations unless added as a separately approved requirement.
- Automatic e-Tax Invoice / e-Receipt submission. Keep the document model extensible, but validate the applicable Revenue Department integration requirements before implementing submission.

## 4. System Architecture

### Logical components

1. **POS Frontend** ΓÇö React application for checkout and back-office screens.
2. **Local POS data layer** ΓÇö SQLite database, local catalogue cache, transaction store, and sync outbox/inbox.
3. **Rust API** ΓÇö Axum routes, application services, domain rules, repositories, authentication, and synchronization endpoints.
4. **PostgreSQL** ΓÇö central source of truth for accepted sales, inventory ledger, customers, products, payments, and tax documents.
5. **Optional infrastructure** ΓÇö Redis only when a concrete cache, rate-limit, or background-job need exists. It is not a v1 prerequisite.

### Data ownership

- A POS device must persist a completed local sale before showing it as safely recorded.
- A local sale receives a globally unique UUID before synchronization.
- PostgreSQL is authoritative for centrally accepted records, central inventory totals, and centrally allocated tax-document numbers.
- A local sale is not silently overwritten during synchronization. Conflicts must be reported and resolved by explicit business rules.
- Use append-only stock movements and immutable issued tax-document snapshots. Corrections use reversal/return/credit/debit documents rather than rewriting historical records.

### Hybrid synchronization rules

- Use an outbox table on each POS device. Each queued event has an event UUID, device UUID, entity UUID, event type, schema version, payload, creation time, retry state, and last error.
- The server stores processed event IDs in an inbox/idempotency table with a unique constraint. Replaying an event must return the previous result, not create another sale.
- Synchronize in dependency order: device/user context, catalogue and tax configuration downloads, then sales and payments uploads.
- Use explicit server acknowledgements and retry with bounded exponential backoff.
- Keep local and server timestamps in UTC; render business dates in `Asia/Bangkok`.
- Record both `occurred_at` (device event time) and `received_at` (server receipt time).
- Do not rely on device clocks for globally unique document numbering.
- Tax documents requiring legally controlled numbering should be issued online, or use a formally designed preallocated number range with audit controls. Do not invent a local number while offline and later assume it is legally valid.
- Offline checkout may use cached product/price/tax configuration. Clearly flag stale configuration and define a maximum permitted offline age before production.

## 5. Database Design Principles

- PostgreSQL is the central database; SQLite is a device-local operational database.
- Use UUID primary keys for records that cross the synchronization boundary.
- Use `NUMERIC(18,2)` or a more precise explicitly chosen scale for money; never use floating-point types for currency or tax calculations.
- Store quantities using a suitable `NUMERIC` scale to support fractional units where required.
- Store currency code (initially THB) and tax calculation inputs/results as transaction snapshots.
- Use foreign keys, unique constraints, check constraints, and indexes for business invariants.
- Use UTC timestamps (`TIMESTAMPTZ`) in PostgreSQL.
- Use soft deletion only for master data where appropriate. Never physically delete issued sales, payments, stock movements, or tax documents.
- Store tax rate and tax treatment on each transaction line/document snapshot so later rate changes do not rewrite history.
- Use database migrations for every schema change; do not rely on manual production schema edits.

### Core PostgreSQL table groups

| Module | Main tables |
|---|---|
| Business | `business_profile`, `branch_profile` |
| Identity | `users`, `roles`, `permissions`, `user_roles`, `role_permissions`, `refresh_tokens` |
| Devices | `pos_devices`, `device_sessions` |
| Catalogue | `categories`, `units`, `products`, `product_barcodes`, `price_lists`, `product_prices` |
| Inventory | `stock_balances`, `stock_movements`, `stock_receipts`, `stock_receipt_items`, `stock_adjustments`, `stock_adjustment_items` |
| Parties | `customers`, `suppliers` |
| Sales | `sales`, `sale_items`, `sale_discounts`, `sales_returns`, `sales_return_items` |
| Payments | `payment_methods`, `payments`, `payment_allocations` |
| Purchasing | `purchases`, `purchase_items`, `purchase_payments` |
| Tax | `tax_rates`, `tax_profiles`, `tax_documents`, `tax_document_items`, `tax_summaries`, `withholding_tax_records` |
| Synchronization | `sync_devices`, `sync_inbox`, `sync_outbox` (local), `sync_cursors` |
| Audit | `audit_logs`, `document_sequences` |

The exact tax-document subtype and required fields must be checked against current Thai Revenue Department rules before production use.

## 6. Proposed API Boundaries

- `/api/v1/auth` ΓÇö login, refresh, logout, current user.
- `/api/v1/business` ΓÇö business and branch profile.
- `/api/v1/users` ΓÇö users, roles, permissions.
- `/api/v1/devices` ΓÇö device registration and status.
- `/api/v1/catalog` ΓÇö categories, products, barcodes, prices, units.
- `/api/v1/inventory` ΓÇö balances, receipts, adjustments, movement history.
- `/api/v1/customers` and `/api/v1/suppliers`.
- `/api/v1/sales` ΓÇö checkout, sale details, voids, returns.
- `/api/v1/payments` ΓÇö payment methods and payment records.
- `/api/v1/purchases` ΓÇö purchasing and purchase tax data.
- `/api/v1/tax` ΓÇö tax configuration, documents, and reports.
- `/api/v1/sync` ΓÇö catalogue pull, event push, acknowledgements, cursor.
- `/api/v1/reports` ΓÇö sales, stock, and tax reports.
- `/api/v1/audit` ΓÇö authorized audit queries.

## 7. Implementation Roadmap

Statuses: **Not started**, **In progress**, **Blocked**, **Done**. Update this plan whenever a phase is completed or a decision changes.

| Phase | Deliverables | Acceptance criteria | Status |
|---|---|---|---|
| 0. Planning & specification | This plan, project structure, ERD, schema specification, API conventions, ADRs | Decisions and scope reviewed; no unresolved schema-critical questions | In progress |
| 1. Foundation | Rust workspace, Axum bootstrap, config, tracing, health endpoint, Docker Compose, PostgreSQL, SQLx migrations, React/Vite shell | Backend and frontend start locally; health check works; database migration runs from clean state | Not started |
| 2. Identity & business setup | Business/branch profile, users, roles, permissions, refresh-token lifecycle, device registration | Authorized and unauthorized API tests pass; initial manager account can be provisioned securely | Not started |
| 3. Catalogue & inventory | Categories, units, products, barcode, prices, stock receipts, adjustments, stock ledger | Stock balance is reproducible from movements; validation and audit tests pass | Not started |
| 4. Sales & payments | POS checkout, sale items, discounts, payment methods, split payments, returns/voids | Sale totals reconcile; duplicate checkout requests cannot create duplicate sales | Not started |
| 5. Hybrid offline & sync | SQLite schema, local transaction commit, outbox/inbox, retries, conflict handling, catalogue sync | POS can record offline sale, restart, reconnect, sync once, and reconcile with server | Not started |
| 6. Tax & documents | Tax engine, tax snapshots, receipts, tax invoices, credit/debit notes, purchase/sales tax reports | Calculation test matrix passes; issued documents are immutable and auditable | Not started |
| 7. Reports & production hardening | Reports, audit review, backups, restore drill, security tests, load tests, deployment guide | Restore verified; critical workflows tested; production checklist signed off | Not started |

## 8. Testing Strategy

- Unit tests for domain rules, rounding, discounts, VAT modes, and document state transitions.
- Integration tests against PostgreSQL for repositories, constraints, and migrations.
- API tests for authentication, authorization, idempotency, and validation.
- SQLite tests for offline transaction durability and schema compatibility.
- Sync tests for duplicate delivery, out-of-order delivery, retry, interrupted upload, and conflict reporting.
- End-to-end tests for checkout, payment, return, and tax-document workflows.
- Backup/restore test before any production activation.

## 9. Security, Audit, and Operations

- Hash passwords with Argon2id or an appropriately maintained password-hashing implementation.
- Store refresh tokens hashed; rotate and revoke them.
- Enforce authorization on the server, not only in the frontend.
- Validate all API input and apply rate limits to authentication endpoints.
- Keep secrets out of source control; provide `.env.example` only.
- Audit sensitive changes, stock adjustments, refunds, voids, tax-document issuance, and permission changes.
- Encrypt transport with TLS in production and protect local device storage according to deployment risk.
- Define backup retention and test restore procedures.
- Never log passwords, access tokens, refresh tokens, or full payment secrets.

## 10. Risks and Decisions to Validate

1. **Thai tax compliance:** confirm exact document requirements, numbering, cancellation/correction procedures, tax rounding, and e-Tax obligations with current official guidance or a qualified tax professional.
2. **Offline tax documents:** define which documents can be issued offline and how number allocation is controlled before enabling the workflow.
3. **Payment reconciliation:** define supported payment types and treatment of partial/split payments, refunds, and payment failures.
4. **Offline stock:** multiple devices may sell the same cached stock. Define whether negative stock is allowed and how the central server reconciles it.
5. **Device trust:** define registration, revocation, and recovery when a POS device is lost or replaced.

## 11. Progress Log

- 2026-12-04 ΓÇö Confirmed hybrid mode, single business, single branch, simple shared stock, full tax scope, and tax-reporting (not General Ledger) accounting scope.
- 2026-12-04 ΓÇö Created initial project plan and proposed structure documentation. Implementation has not started.
 
- 2026-12-04 - Added README, Git ignore rules, and proposed physical database schema specification at docs/database/schema.md. 
- 2026-12-04 - Next gate: review the physical schema and resolve open decisions before generating SQLx migrations. 


## Authentication & RBAC foundation (2026-12-07)

- [x] Add Argon2id password hashing and one-time initial Manager bootstrap command.
- [x] Add short-lived JWT access tokens and hashed opaque refresh tokens.
- [x] Add login, refresh, logout and current-user API routes.
- [x] Add database-backed role/permission lookup helper.
- [x] Add refresh-session family metadata migration.
- [ ] Add refresh-token family reuse detection and session revocation.
- [ ] Add login throttling, password change/reset and account administration.
- [ ] Integrate authentication with the PWA and add API integration tests.

## Confirmed product and technical decisions

- Operating model: hybrid online/offline Web PWA; single business, single branch, one shared stock pool.
- Backend: Rust + Axum + Tokio + SQLx modular monolith; PostgreSQL central database; OpenAPI/Utoipa planned.
- Frontend: React + TypeScript + Vite + Tailwind CSS; English default with English/Thai switching.
- Browser-local persistence: IndexedDB; offline sale and sync outbox must commit atomically. Service Worker caches app shell/static assets only.
- Tax: full tax documents and reporting; General Ledger is outside v1. Currency: THB; business timezone: Asia/Bangkok.
- Stock: simple shared stock. Only Manager may override negative-stock prevention.
- Product units: configurable catalogue; each product has one base unit and direct product-specific purchase/sale conversion factors. Posted transaction unit/conversion snapshots remain immutable.
- Payment methods are configurable; split tender is supported; confirmed sale requires tender total equal to grand total. External settlements are manually confirmed in v1.
