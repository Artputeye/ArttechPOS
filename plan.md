# ArttechPOS Project Plan

> Project root: `D:\@Project\ArttechPOS`  
> Document purpose: source of truth for scope, architecture decisions, milestones, and implementation progress.  
> Last updated: 2026-12-10
> Overall status: **In progress** - PostgreSQL schema, Rust API, Username/Password authentication, POS workflows, and LAN client development access are implemented; production LAN hosting and concurrent-client validation remain.

## 1. Product Goal

Build a reliable Point of Sale (POS) system for one business and one branch. One computer hosts the application server and PostgreSQL database; this computer can also run a POS browser. Other POS computers/tablets connect to the same server over the store LAN. Internet access is not required for normal in-store sales while the server and LAN remain available. The system must support Thai tax documents and tax reports, while keeping general-ledger accounting outside the initial scope.

## 2. Confirmed Decisions

| Area | Decision |
|---|---|
| Product | ArttechPOS |
| Business model | Single business |
| Branches | One branch |
| Inventory | Simple shared stock; no multi-warehouse in v1 |
| Operating mode | Local server with multiple LAN browser clients |
| Tax scope | Full tax-document and tax-report workflow |
| Accounting scope | Tax reports; no General Ledger in v1 |
| Backend | Rust, Axum, Tokio |
| Central database | PostgreSQL on the server computer |
| POS local database | None for normal checkout; server database is authoritative |
| Frontend | React, TypeScript, Vite |
| UI styling | Tailwind CSS |
| Database access | SQLx with checked migrations |
| API specification | OpenAPI via Utoipa |
| Authentication | Access token + refresh token; role/permission authorization |
| Deployment | Docker Compose for development and initial self-hosted deployment |

### Architectural direction

Use a **Modular Monolith** for the Rust API, with clear module boundaries and one deployable backend. Use a **Centralized Local Server**: the server computer hosts the React web app, Rust API, and PostgreSQL. All POS clients use the same-origin web app over LAN and submit sales directly to the server API. PostgreSQL is the single source of truth for sales and shared stock. Authentication is the existing Username/Password login with server-managed sessions and backend RBAC.

An internet outage must not interrupt sales inside the store as long as the server computer and LAN remain available. If the server computer itself is unavailable, client machines cannot complete sales; backup and recovery are handled as an operations requirement, not by a second offline checkout system.

The single-branch/single-stock design should avoid unnecessary branch and warehouse workflows in v1. Keep a business profile and branch identity in configuration and relevant records so future expansion does not require redesigning every transaction.

## 3. Scope

### In scope for v1

- Business profile and tax registration information.
- One branch and one shared stock balance.
- User accounts, roles, permissions, and normal Username/Password login.
- Product catalogue, categories, units, barcodes, and prices.
- Stock receipts, adjustments, and immutable stock movement history.
- POS cart, checkout, sales, payments, void/return workflow.
- Customers and suppliers.
- Multiple POS browser clients connected to one server over LAN.
- Atomic, idempotent online checkout directly against the central PostgreSQL database.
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
2. **Local POS data layer** ΓÇö IndexedDB database, local catalogue cache, transaction store, and sync outbox/inbox.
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

- PostgreSQL is the central database; IndexedDB is the browser-local operational database.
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
| 1. Foundation | Rust workspace, Axum bootstrap, config, tracing, health endpoint, Docker Compose, PostgreSQL, SQLx migrations, React/Vite shell | Backend and frontend start locally; health check works; database migration runs from clean state | Done |
| 2. Identity & business setup | Business/branch profile, users, roles, permissions, refresh-token lifecycle, device registration | Authorized and unauthorized API tests pass; initial manager account can be provisioned securely | In progress |
| 3. Catalogue & inventory | Categories, units, products, barcode, prices, product images, stock receipts, adjustments, stock ledger | Stock balance is reproducible from movements; validation and audit tests pass | In progress - product image upload and product-unit lookup for receiving/adjustments implemented; broader product editing remains |
| 4. Sales & payments | POS checkout, sale items, promotions/discounts, payment methods, split payments, returns/voids | Sale totals reconcile; duplicate checkout requests cannot create duplicate sales | In progress - checkout, split tender, idempotency, immutable receipt detail, printing, Manager void/refund, product-scoped discounts and buy-X-get-Y promotions implemented; promotion stacking and broader rules remain |
| 5. Local server & LAN clients | Server-hosted web app/API, LAN access, shared PostgreSQL checkout, multi-client concurrency | Multiple clients can login and sell through one server; internet loss does not interrupt LAN checkout | In progress - API defaults to 0.0.0.0 and Vite dev server now accepts LAN clients; production same-origin hosting and concurrent-client validation remain |
| 6. Tax & documents | Tax engine, tax snapshots, receipts, tax invoices, credit/debit notes, purchase/sales tax reports | Calculation test matrix passes; issued documents are immutable and auditable | In progress - immutable non-VAT baseline, receipt printing and Manager tax-version administration are implemented; VAT engine/documents/reports remain gated until VAT registration |
| 7. Reports & production hardening | Reports, audit review, backups, restore drill, security tests, load tests, deployment guide | Restore verified; critical workflows tested; production checklist signed off | Not started |

## 8. Testing Strategy

- Unit tests for domain rules, rounding, discounts, VAT modes, and document state transitions.
- Integration tests against PostgreSQL for repositories, constraints, and migrations.
- API tests for authentication, authorization, idempotency, and validation.
- IndexedDB tests for offline transaction durability and schema compatibility.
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
- [x] Detect refresh-token reuse and revoke the full session family.
- [x] Set refresh tokens only as scoped HttpOnly cookies; require same-origin Origin/Host validation and request marker for refresh/logout.
- [x] Integrate the PWA login screen, in-memory access-token session, automatic refresh and authenticated workspace shell.
- [x] Add English/Thai authentication strings and a same-origin Vite API proxy.
- [x] Add PostgreSQL-backed login throttling: 5 attempts per account and 30 per client IP per 15-minute window; 15-minute lockout and Retry-After response.
- [x] Add trusted reverse-proxy IP resolution using an explicit IP/CIDR allowlist; ignore forwarded headers from untrusted peers and safely fall back on malformed chains.
- [x] Add self-service password change and Manager-assisted password reset with session revocation, forced reset flag, permission check, and audit trail.
- [x] Add per-user auth_version checks so password changes/resets immediately invalidate existing access tokens.
- [ ] Add user account administration (list/create/activate/deactivate and controlled role assignment).
- [x] Add PostgreSQL API integration tests for login, password change/reset, forced-reset authorization gate, refresh rotation/reuse, logout, current-user lookup, CSRF/origin checks, and database-backed RBAC.
- [x] Add Playwright browser tests for login failure, English/Thai switching, successful login, forced password reset/change, HttpOnly refresh-cookie persistence after reload, and logout.
- [ ] Complete production same-origin LAN hosting and multi-client concurrency verification.

## Confirmed product and technical decisions

- Operating model: one local server computer hosting the web app, Rust API, and PostgreSQL; multiple POS browser clients connect over LAN; single business, single branch, one shared stock pool.
- Backend: Rust + Axum + Tokio + SQLx modular monolith; PostgreSQL central database; OpenAPI/Utoipa planned.
- Frontend: React + TypeScript + Vite + Tailwind CSS; English default with English/Thai switching.
- Browser-local persistence: IndexedDB may be used for non-authoritative UI cache only; normal sales and stock are committed directly to the server database. No local offline sales queue is required.
- Tax: full tax documents and reporting; General Ledger is outside v1. Currency: THB; business timezone: Asia/Bangkok.
- Stock: simple shared stock. Only Manager may override negative-stock prevention.
- Product units: configurable catalogue; each product has one base unit and direct product-specific purchase/sale conversion factors. Posted transaction unit/conversion snapshots remain immutable.
- Payment methods are configurable; split tender is supported; confirmed sale requires tender total equal to grand total. External settlements are manually confirmed in v1.

- 2026-12-07 - Added PostgreSQL-backed authentication/RBAC integration coverage; 8 Rust tests pass against arttechpos_migration_clean_test. Rust format check and Clippy with warnings denied also pass.

- 2026-12-07 - Added Playwright Chromium browser tests for the PWA authentication flow; 3 tests passed with no failures, flaky tests, or skips. Build and lint also pass.

- 2026-12-07 - Added persistent PostgreSQL login throttling by normalized account identifier and TCP peer IP. Account/IP thresholds and lockout windows are configurable; hashed keys only are stored. Clean test DB migration and 9 Rust tests (including account and IP throttling) pass.


- 2026-12-07 - Added trusted reverse-proxy IP allowlisting for login throttling. X-Forwarded-For is parsed only from configured proxy peers, traversed right-to-left, bounded to 16 hops/2 KiB, and falls back to the TCP peer for malformed input. Added IPv4/IPv6 and spoofing tests.

- 2026-12-07 - Added self-service password change and Manager-assisted password reset. Both revoke all active refresh sessions; Manager reset requires users.password.reset and an audit reason, sets password_reset_required, and the PWA now exposes an English/Thai password-change form.
- 2026-12-07 - Added per-user auth_version to access tokens. Authenticated API requests compare token version with PostgreSQL; self-service password changes and Manager resets increment the version and revoke refresh sessions atomically. Integration coverage verifies immediate invalidation of old access tokens.


### User Account Administration (done)

- Manager-only staff listing, account creation, activation/deactivation, role assignment, and password reset UI/API.
- Only built-in Manager and Cashier roles are assignable in v1; newly created users must change their temporary password.
- Account status and role changes invalidate access tokens and refresh sessions; audit records are written transactionally.
- Prevent self-deactivation and removal/deactivation of the last active Manager.
- Validate migration and authorization behavior against the isolated arttechpos_migration_clean_test database; do not run this migration against production.

## Business & Branch Setup (2026-12-07)

- [x] Add Manager-only business profile read/update API at GET/PUT /api/v1/business.
- [x] Add business identity fields: legal/trading name, Thai 13-digit tax ID, optional head-office code, registered address, contact details, VAT registration state, and THB base currency.
- [x] Add the single active branch identity, branch code, head-office flag, address and contacts.
- [x] Save the business and branch together in one database transaction; initial setup cannot leave only one side created.
- [x] Record before/after snapshots for both entities in the immutable audit log.
- [x] Enforce business.read/business.update permissions on the API; assign them only to Manager.
- [x] Validate required fields, Thai tax-ID length/format, email format, and field lengths.
- [x] Validate migration and API behavior on arttechpos_migration_clean_test; do not modify production data.
- [ ] Confirm the real legal name, tax ID, VAT registration status, address, and branch code with the business owner before entering operational data.
- [ ] Device registration remains in Identity & Business Setup before the phase can be considered fully complete.

VAT rate, tax-inclusive/exclusive pricing, tax invoice formats and document sequences remain in the Tax Configuration phase; this screen stores identity and VAT registration state only.

## Catalogue & Inventory (in progress)
- [x] Add Manager-only catalogue and inventory permissions; grant Cashier read-only catalogue and stock access.
- [x] Add authenticated category and configurable unit list/create/update API.
- [x] Add product creation/list API with one base unit, direct product-specific unit conversions, optional primary barcode, and retail unit prices.
- [x] Add atomic stock receipt and adjustment workflows with base-unit movement snapshots and posted-document immutability.
- [x] Add authenticated product-unit lookup for purchase receiving and stock adjustment forms.
- [x] Add Manager product-image upload (JPEG/PNG/WebP, 2 MB limit) with persistent Docker volume storage.
- [x] Add product-scoped percentage/fixed discounts and buy-X-get-Y promotions with server-authoritative checkout calculation.
- [x] Add English/Thai catalogue and inventory screens for categories, configurable units, products, receiving, adjustments, balances and movements.
- [x] Apply and verify migrations 007-009 on arttechpos_migration_clean_test; confirm 13/13 migrations, RBAC grants and nine immutable-history triggers.
- Rules: no conversion chains; never silently round quantities; conversion factors are product-specific; posted movement history is immutable.

## Sales & POS Checkout (in progress)

- [x] Add POS sale, sale-item and payment tables with immutable posted records and a daily sequence-backed receipt number.
- [x] Add authenticated product search by name, SKU and barcode, including sellable product-unit prices and current base-unit stock.
- [x] Add atomic checkout with unit-conversion snapshots, base-unit stock deduction, stock movement and audit records.
- [x] Enforce Manager-only negative-stock override; Cashier can complete ordinary sales but cannot sell beyond available stock.
- [x] Support Cash, Bank Transfer, PromptPay QR, Credit/Debit Card and E-wallet, including split tender and cash received/change.
- [x] Protect checkout retries with an idempotency key and a database transaction lock.
- [x] Add English/Thai POS terminal UI with product search, cart, quantity entry, split payment and recent sales.
- [x] Apply and verify migration 009 on arttechpos_migration_clean_test; confirm 13/13 migrations, 14 permissions, 27 application tables, 9 immutable-history triggers and clean test fixtures.
- [x] Validate mixed-unit checkout (one case of 24 plus two bottles), cash change, split tender, idempotent retry, Cashier sale and Manager-only overselling in the PostgreSQL integration test.
- [x] Verify the complete Playwright browser suite (6/6), including split-tender checkout and recent-sales refresh.
- [ ] Add discounts and tax calculation after Tax Configuration is designed and approved.
- [x] Add Manager-only void/refund/return workflows with compensating stock/payment records; never mutate posted sale history.
- [x] Add receipt detail retrieval, immutable business/branch/cashier snapshots and printable non-VAT receipt.
- [x] Add Dexie IndexedDB stores for user-scoped catalogue cache, offline sale records, outbox and metadata; sale and outbox writes use one atomic transaction.
- [x] Add a 24-hour maximum cached-catalogue freshness window and a Service Worker that caches only the app shell/static assets, never API or health responses.
- [x] Add authenticated POST /api/v1/sync/sales using the shared server checkout workflow; bind new checkout idempotency keys to a SHA-256 request fingerprint and reject changed-payload reuse.
- [x] Validate migrations 018-019 on arttechpos_migration_clean_test (19/19; 33 application tables, 18 permissions), Rust tests (22/22, including PostgreSQL device/snapshot integration), formatting, Clippy with warnings denied, frontend typecheck/lint/build and Playwright E2E (7/7).
- [x] Implement Manager-controlled POS device enrollment/revocation, staff assignment, non-extractable browser P-256 key storage, two-minute one-time challenge proof and server-signed user/device-bound catalogue snapshots with a 24-hour expiry.
- [x] Store the signed snapshot and catalogue atomically in Dexie using a user-scoped compound key; reject cache use after server expiry or detected local clock rollback.
- [x] Add authenticated POST /api/v1/offline/snapshots/verify to validate snapshot HMAC, exact serialized-payload hash, issue timestamps, 24-hour expiry, user/device binding and current device revocation state against PostgreSQL; the snapshot panel calls this endpoint before persisting a newly issued snapshot.
- [ ] Integrate the same verifier into the future offline sale-ingestion transaction; the current verification endpoint is online-only and does not accept sales.
- [x] Create a separate empty disposable PostgreSQL database, arttechpos_offline_verify_test, owned by arttechpos; apply all 19 SQLx migrations from an empty state and run the PostgreSQL-backed integration scenario against this database without changing arttechpos_migration_clean_test.
- [ ] Implement secure offline cashier reauthentication using a user-verification-capable authenticator; do not store passwords, password-equivalent verifiers, access tokens or refresh tokens in IndexedDB.
- [ ] Implement retry/backoff coordinator, server acknowledgements, device-scoped inbox/outbox and reconciliation tests.
- Limitation: offline checkout remains disabled. Cached prices are display-only; the server remains authoritative for online checkout. Offline Manager oversell is not permitted without a signed Manager grant bound to an enrolled device.
- Limitation: current checkout is online-only. Tax status is not_registered and no VAT is charged; checkout rejects VAT-registered or inconsistent settings until the VAT workflow is implemented.
## Tax Configuration baseline (2026-12-08)

- [x] Record the explicitly confirmed current state: the business is not VAT registered.
- [x] Add an append-only, versioned tax configuration baseline with VAT status not_registered and calculation mode not_applicable.
- [x] Ensure each newly posted POS sale snapshots the active tax-registration status; current sales store zero tax and do not calculate or collect VAT.
- [x] Add receipt detail retrieval and a printable receipt clearly labeled as a receipt, not a tax invoice.
- [x] Add Manager-controlled append-only tax configuration versioning, audit reason and synchronized business VAT status. Changes are immediate; backdated/scheduled changes are rejected. VAT activation blocks checkout until the VAT engine is ready.
- [ ] Validate legal name, tax ID, branch address and receipt numbering against actual business records before production use.
- [ ] Review Thai receipt/tax-document requirements with a qualified tax professional before production activation.

The current implementation does not issue a VAT tax invoice, abbreviated tax invoice, debit note or credit note. It records non-VAT sales and prints a receipt only. Tax configuration history is append-only; future VAT activation creates a new version and blocks checkout until VAT calculations and compliant documents are implemented.

### Receipt, return and tax administration implementation (2026-12-08)

- [x] Add immutable checkout snapshots for business legal/trade name, tax ID, address, branch and cashier identity.
- [x] Add receipt detail API and print layout with a clear non-VAT receipt notice; old sales without snapshots are not retroactively populated from current identity.
- [x] Add Manager-only full void and partial/full item refund with reason, tender method, idempotency, quantity/precision checks, immutable adjustment records and compensating stock movements.
- [x] Derive recent-sale state from adjustment history without changing immutable posted sale headers.
- [x] Add Manager-only tax status view/change, append-only versioning, audit reason and protection against retroactive/scheduled effective dates.
- [ ] Validate the actual registered business identity, branch details and receipt numbering before production use.
- [ ] Have a qualified Thai tax professional review the receipt format and business-specific receipt obligations before production activation.
- [ ] Implement VAT rates, inclusive/exclusive calculation, compliant tax invoices, credit/debit notes and tax reports only after VAT registration is confirmed.
- 2026-12-08 - Added online server-side signed-snapshot verification. The endpoint checks HMAC, persisted payload hash and issue timestamps, exact 24-hour expiry, authenticated user/device binding and current revocation state. The PWA verifies the envelope before writing it to IndexedDB. This is not an offline sale-ingestion endpoint; offline checkout remains disabled.
- 2026-12-08 - Created isolated arttechpos_offline_verify_test using the verified local PostgreSQL admin credential and app role ownership. Applied 19/19 migrations; schema contains 33 application tables. PostgreSQL integration passed (23/23 Rust tests, including snapshot issue/verify, tamper rejection and post-revocation rejection); fixture cleanup verified zero POS devices and zero snapshot issue rows. Existing arttechpos_migration_clean_test and production data were not modified.

## Historical implementation - Secure offline cashier reauthentication (2026-12-08; superseded for v1 checkout by ADR 0012)

Completed foundation:
- Added webauthn-rs 0.6.2 server-side passkey registration with required user verification.
- Registration requires the current password again plus a one-time P-256 signature from the enrolled browser device key; the five-minute WebAuthn ceremony is server-persisted and bound to the signed-in user and active assigned device.
- Added credential storage and list/revoke API routes. Only verified credential public material is stored; no password, passkey private key, access token or refresh token is stored in IndexedDB.
- Added cashier UI to register a passkey and local/production RP configuration settings.
- Backend cargo check and frontend typecheck/lint/production build have passed for this implementation revision.

Validation passed (2026-12-08):
- arttechpos_offline_verify_test: 20/20 SQLx migrations applied; 35 application tables present.
- cargo test --workspace: 23 passed, 0 failed; PostgreSQL integration includes passkey listing, password reauthentication, a one-time P-256 device signature that is consumed, RP ID, required user verification, ES256 option and server-side ceremony binding.
- cargo fmt --all -- --check and cargo clippy --workspace --all-targets -- -D warnings passed.
- Frontend typecheck, oxlint (0 warnings/0 errors), and production build passed. Vite reports the existing large-chunk advisory (>500 kB).
- Test cleanup verified zero app users, business/branch fixtures, devices, snapshot issues, passkey registrations and passkey credentials; the baseline not-registered tax configuration remains.
- git diff --check passed. No production database was accessed and no commit/push was made.
## Historical implementation - Offline assertion and grant design (2026-12-09; not part of active v1 checkout)

- Added proposed ADR 0010 defining a browser-verifiable server-signed grant bound to the assigned user, enrolled device, active ES256 passkey and persisted catalogue snapshot.
- Each offline unlock uses a fresh 32-byte challenge generated in memory, a WebAuthn assertion with required user verification, local verification of origin/RP ID/UP+UV flags/signature, and a separate enrolled-device key signature. Challenges and successful sessions are not persisted.
- IndexedDB rollback is explicitly not treated as a security boundary. The protocol assumes the trusted app origin/runtime is not compromised; server-side sync must re-check grant, snapshot, current revocation and authorization before acknowledging sales.
- Grant signing uses a dedicated server-only ECDSA P-256 key, separate from AUTH_JWT_SECRET, with a pinned frontend public key and key ID/rotation plan.
- Scope is ordinary sale creation only. Offline Manager oversell, tax-document issuance and administrative actions remain excluded.

Implementation status:
- [x] Add dedicated signing-key configuration, grant persistence, issuance API and P-256 signature test vectors. Migration 20261209000100 is applied to the isolated verification database and its SQLx SHA-384 checksum is registered.
- [x] Implement browser-side grant signature and snapshot binding verification, local WebAuthn assertion verification, fresh challenge handling, and enrolled-device proof. Browser tests cover valid grants, tampered claims/snapshot, expiry, wrong origin/RP ID, unsupported scope, user mismatch and a virtual authenticator.
- [x] Integrate fresh challenge, required user verification and enrolled-device proof into an in-memory offline unlock flow. Successful unlock state is not persisted.
- [x] Add Chromium virtual-authenticator E2E coverage for successful user-verified unlock. Grant validation now also enforces exact browser origin and an RP ID valid for the current hostname.
- [x] Add PostgreSQL-backed Axum API integration coverage using isolated P-256 fixture keys. Verify signed payload, raw P-256 signature, user/device/passkey/snapshot binding, scope, expiry cap, cache-control, persisted grant row/hash and rejection after passkey revocation.
- [x] Add negative WebAuthn assertion tests for missing UV, altered challenge, altered signature and wrong credential. The verifier is extracted into a directly testable function and is also exercised by the Chromium virtual-authenticator happy-path test.
- [x] Define ADR 0011 for device-signed offline sale events, grant/snapshot/device/passkey/user revalidation, transactional idempotency, durable acknowledgements, retry/backoff and explicit reconciliation.
- [x] Add initial offline_sale_ingestion persistence migration with device-scoped event identity, payload fingerprint, unique sale binding and durable acknowledgement storage. Migration applied and verified in isolated arttechpos_offline_verify_test; SQLx migration ledger entry and SHA-384 checksum registered and verified. API integration now verifies transactional ingestion and replay.
- [x] Persist the exact signed catalogue snapshot JSON and VAT-registration metadata in offline_snapshot_issue; compare current product identity, sellable unit, precision, conversion factor, active price and business VAT-registration state before accepting an offline sale. Missing/changed snapshot data fails closed with HTTP 409.
- [x] Implement grant- and device-proof-verified POST /api/v1/sync/sales; revalidate persisted grant, user, permission, assigned device, passkey and snapshot under row locks. The endpoint does not require or persist a bearer token.
- [x] Extract shared authoritative checkout logic and execute sale, stock movement, and durable offline acknowledgement in one PostgreSQL transaction. Offline path cannot use Manager negative-stock override and never accepts client prices, tax, stock, product descriptions or unit conversions.
- [x] Add device-scoped event idempotency, stable event ID/payload fingerprint, changed-payload HTTP 409, durable acknowledgement and replay indicator.
- [x] Implement IndexedDB device-scoped sync queue, atomic event claiming, exponential backoff with jitter, acknowledgement matching, and blocked-event preservation. Coordinator is implemented but not yet wired to an offline checkout UI.
- [x] Validate the isolated PostgreSQL API path for successful ingestion, concurrent duplicate delivery, durable replay, changed-payload conflict, invalid device signature, revoked passkey, revoked device/grant, inactive user, expired snapshot, cashier oversell rejection and rollback/no acknowledgement on stock conflict.
- [x] Inject an acknowledgement-table persistence failure and verify the sale row, stock balance/movement and acknowledgement all roll back atomically.
- [x] Verify stale price, case-to-base conversion, product identity and business VAT-registration changes are rejected with HTTP 409 and no durable acknowledgement.
- [x] Verify genuine grant expiry and acknowledgement recovery: accept a sale under a 3-second grant, recover its exact acknowledgement after expiry without creating a duplicate, and reject a new event with the expired grant (HTTP 403, no acknowledgement). Isolated PostgreSQL API integration passed.
- [x] Add browser E2E coverage for transient retry, no bearer-token transmission, matching acknowledgement, atomic local transition to synced/acknowledged, and WebAuthn rejection for missing UV, wrong credential, altered challenge/signature, wrong origin, cross-origin assertion and wrong RP ID.

Still blocked:
- Browser grant verification, virtual-authenticator positive/negative tests, offline sync retry/ack E2E, and grant/sale-ingestion API integration (including post-expiry acknowledgement recovery) pass against isolated arttechpos_offline_verify_test using test-only signing material. The code-level review is documented in docs/security/offline-pos-security-review.md; physical authenticator testing and final security sign-off remain outstanding.
- Production/dev-environment issuance remains disabled until an operator configures the dedicated P-256 private key in the backend secret environment and pins its public coordinates in the frontend as `VITE_OFFLINE_GRANT_PUBLIC_KEYS`. The integration test uses a test-only key and does not generate or write any real signing secret.
- Before wiring offline checkout: enforce grant-expiry and idle-timeout on the in-memory unlock session, require that live session for sale creation, complete the physical authenticator matrix, and sign off production key custody/rotation plus the security review.
- Offline checkout, offline tax documents and offline Manager oversell remain disabled.


## Local Server + LAN operating model (2026-12-10)

- Accepted decision: one computer hosts the application server and PostgreSQL database; it may also be used as a POS terminal.
- Other POS terminals open the same web application using the server's reserved LAN IP. All clients use the same PostgreSQL database through the API.
- Authentication is the existing Username/Password login and server-managed session. Passkey/WebAuthn, device enrollment, signed offline grants, and browser-local offline sale queues are not required for normal checkout.
- The API already defaults to `APP_HOST=0.0.0.0`; the Vite development server is configured to listen on `0.0.0.0:5173` and proxy API/health requests to the backend.
- PostgreSQL remains bound to localhost and is not exposed directly to LAN clients.
- Internet failure is tolerated while the server and LAN are running. Server failure stops checkout on all clients; backup/restore and UPS planning are the recovery controls.
- Earlier offline device/passkey/grant/sync work is retained as dormant historical code and migration history for now, but its management panels are removed from the normal POS workspace. It is not part of the active checkout path.
- Remaining work: package the production frontend and API behind one same-origin LAN endpoint, document Windows firewall/static-IP setup, and test simultaneous sales from multiple browsers.

- 2026-12-10 - Accepted ADR 0012 for a single local server with multiple LAN browser clients and Username/Password session login. Vite now binds to 0.0.0.0:5173 and proxies API/health to the local backend; the offline device/passkey/snapshot panels were removed from the normal workspace. User .env APP_HOST was verified as 0.0.0.0; .env was not modified. Frontend typecheck, lint, production build, and Playwright E2E (11/11) passed. LAN access from a separate physical client and production same-origin hosting remain to be verified/implemented.


## Docker Compose deployment foundation (2026-12-10)

- Added a multi-stage Dockerfile that builds the React production bundle and Rust API/migration/bootstrap binaries into one runtime image.
- Added deploy/docker/compose.yaml with separate PostgreSQL 18, application, and one-shot migration services. PostgreSQL uses a named persistent volume and is not published to the host/LAN.
- Added a production environment template, backup/restore scripts, Docker build context exclusions, and deployment instructions.
- API serves the built frontend from the same origin; unknown API paths return 404 rather than the SPA document.
- Validation: cargo check --workspace passed; cargo test --workspace passed (30 tests); frontend typecheck, lint, and production build passed; Docker Compose config validation passed.
- Limitation: Docker CLI configuration could be validated, but Docker Engine was unavailable, so image build/container startup and LAN browser validation remain pending.
- No production database was accessed or changed. No secrets were written to the environment file. No commit or push was performed.

## Project-specific LAN Virtual IP (2026-12-14)

- Accepted ADR 0013: ArttechPOS receives a dedicated secondary IPv4 address on the Windows Server LAN adapter. Docker publishes the app port on that specific host IP, allowing separate projects to reuse a port when their IPs differ.
- `/settings/network` now captures this project's Virtual IP, local domain name, and host port; it generates an administrator-run PowerShell command and the matching MikroTik Static DNS command.
- `deploy/docker/apply-virtual-ip.ps1` detects the active default-route adapter/subnet, rejects an address already configured or observed in the neighbor table, adds the secondary IP, creates a LAN-scoped Windows Firewall rule, backs up `production.env`, and recreates only the app container.
- The browser does not receive Windows administrator or Docker daemon access. MikroTik DNS and DHCP reservation/exclusion remain explicit router-side steps.
- Initial deployment keeps the existing host binding until the administrator chooses and applies an unused Virtual IP. No Windows IP, Router configuration, production database, or Docker volume is changed automatically by the web page.



## Customer-facing Dual Screen (2026-12-11)

- [x] Use a same-computer `/customer-display` window and browser `BroadcastChannel` for the current POS + second-monitor setup.
- [x] Keep display presentation separate from transport behind `CustomerDisplayTransport`; current adapter remains local-only.
- [ ] Future option: add an authenticated LAN relay adapter for a separate tablet/customer display, only when requested; do not add server traffic to local dual-screen mode.
- [x] Add dedicated customer-facing promotion/advertising regions separate from the live basket and amount due. Campaign management/content uploads remain future work.
- Decision recorded in ADR 0013.

## Cross-platform Virtual IP + mDNS (2026-12-14)

- [x] Update `/settings/network` to use a project-specific `.local` hostname and generate Windows and Raspberry Pi setup commands.
- [x] Add Windows mDNS responder based on Python zeroconf, installed as a SYSTEM startup Scheduled Task.
- [x] Add Raspberry Pi OS/Debian Avahi host-record setup script.
- [x] Update the Windows Virtual IP apply script to configure the mDNS responder after binding Docker to the Virtual IP.
- [x] Build a standalone Windows Network Agent installer EXE with the mDNS runtime bundled; the target server does not need Python installed.
- [x] Add a Debian 12+ / Ubuntu 22.04+ / Raspberry Pi OS Linux Network Agent installer using Python standard library, systemd, NetworkManager, and Avahi with the shared Agent API/token contract.
- [ ] Install and validate the Linux Agent on a separate Debian/Raspberry Pi OS host, including systemd startup, Docker-to-host Agent access, Virtual IP persistence, and mDNS resolution.
- [ ] Install and validate the EXE on a separate Windows test host, including Agent health and startup-task recovery.
- [x] Update ADR 0013: MikroTik Local DNS is optional future configuration, not required for the initial mDNS access path.
- [ ] Validate Windows mDNS startup and name resolution from physical Windows, Android, iOS and Linux clients.
- [ ] Validate Raspberry Pi 4 and Pi 5 Avahi behavior on the target LAN.

- Limitation: mDNS depends on multicast UDP 5353 and client resolver support; Android arbitrary `.local` resolution can vary by device/browser.

## Network feature delivery and environment validation (2026-12-17)

- Network Settings UI is implemented in `frontend/src/features/network/NetworkSettings.tsx`. It captures the project-specific Virtual IP, `.local` mDNS hostname, and host port; validates inputs; previews the access URL; and submits the deployment request through the backend Network API. The page also documents Windows and Linux Agent installation.
- The UI can be developed, built, and exercised in Development or Testing; Production is not a prerequisite for rendering or validating the page. Applying a Virtual IP is a privileged host-network operation and must target an explicitly selected non-production test host until end-to-end validation is complete.
- Environment separation is required: Development for UI/API iteration, Testing for real Agent/Virtual-IP/mDNS/Firewall/Docker/rollback validation on isolated Windows and Linux VMs, and Production only after test acceptance and explicit operator approval. Test credentials/Agent tokens and target addresses must not point to Production.
- Phase 2 completed: Windows Network Agent installer rebuilt successfully; PowerShell/Python/Bash syntax checks passed. Installer artifact: `dist/ArttechPOS-Network-Agent-Setup.exe` (10,887,168 bytes; SHA-256 `277B7BB334058866DA7A3A4E79977D8F34733E24256C26F6C93E84A355`).
- Phase 3 completed locally: backend Rust tests passed (33/33); Linux Agent HTTP integration harness passed with the host network-apply command mocked; Windows Agent token/payload validation passed; Rust formatting and `git diff --check` passed. Input validation was aligned across backend and both agents to reject loopback and link-local addresses as well as invalid/reserved addresses.
- Phase 4 pending: create isolated Hyper-V guests on the Windows 11 Pro development host (16 GB RAM). Start with Ubuntu Server using a modest allocation (2 vCPU, 2 GB startup RAM, up to 4 GB if Dynamic Memory is enabled, 32 GB disk); test one VM at a time. Then create a separate Windows VM. Use an External Virtual Switch only after identifying the correct physical adapter and confirming the test IP range is unused. Do not change the Host's primary IP or Production network configuration.
- Real-host checks still required: Agent installation and service/startup recovery; Agent health and authenticated deployment; secondary-IP persistence and conflict handling; Docker binding/recreation; Firewall behavior; mDNS resolution from another LAN client; and rollback/removal. The previous Linux integration harness mocked network changes, so it does not count as host-level validation.
- Production deployment, real Host/Router/Firewall/Docker network changes, and commit/push of the implementation changes remain separate operator-approved steps. Do not automatically deploy to Production after VM tests.
