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

5. 20261207000200_add_login_rate_limiting.sql - persistent hashed account/IP login-attempt buckets.
6. 20261207000300_add_password_management.sql - forced password reset state and Manager password-reset permission.
7. 20261207000400_add_auth_version.sql - per-user access-token version for immediate session invalidation after password changes/resets.
8. 20261207000500_add_user_administration_permissions.sql - Manager permissions for staff listing, account creation, status changes and role assignment.
9. 20261207000600_add_business_profile_permissions.sql - Manager permissions for business and branch profile setup.
10. 20261208000100_add_catalogue_inventory_permissions.sql - catalogue and inventory access permissions for Manager and Cashier.
11. 20261208000200_add_stock_receiving_snapshots.sql - posted receiving documents, unit snapshots, and immutable receipt history.
12. 20261208000300_immutable_posted_stock_adjustments.sql - prevent changes to posted adjustment documents.
13. 20261208000400_create_pos_sales.sql - POS sale headers, immutable sale lines/payments, sale permissions and sequence.
14. 20261208000500_add_non_vat_tax_baseline.sql - append-only non-VAT tax configuration baseline and immutable sale tax-status snapshots.
15. 20261208000600_add_receipts_returns_tax_admin.sql - receipt identity snapshots, immutable void/refund events, Manager-only sales refunds and tax administration.
16. 20261208000700_add_sale_unit_precision_snapshots.sql - immutable unit precision snapshots used to validate partial returns without rounding.
17. 20261208000800_add_checkout_request_fingerprint.sql - SHA-256 request fingerprint for strict checkout idempotency-key reuse validation.
18. 20261208000900_add_offline_device_enrollment.sql - P-256 public keys, assigned staff accounts, one-time challenges, signed snapshot issue records and offline permissions.
19. 20261208001000_harden_offline_device_public_key_constraint.sql - enforce both P-256 public-key coordinates as either NULL or exactly 32 bytes.
20. 20261211000100_create_promotions.sql - Manager-managed customer display campaigns, automatic discount promotions, immutable sale discount snapshots and promotion permissions.
21. 20261211000200_product_images_and_bogo_promotions.sql - Product image metadata, product-scoped discounts and buy-X-get-Y promotion fields.

## Local validation record

- The original three migrations were applied to arttechpos_migration_test and baselined into SQLx's ledger after verifying the schema.
- On 2026-12-07, a separate empty database named arttechpos_migration_clean_test was created with owner arttechpos.
- All three original migrations were applied from empty state by the application role, then a second run completed as a no-op.
- Verification after migration 019: 19/19 successful SQLx ledger rows, 33 application tables (34 public tables including the SQLx ledger), 18 permissions and 13 immutable-history triggers. The two offline security tables and two permissions were added; pos_device gained staff/key binding columns.
- The clean test database is disposable and local. No production database was modified.
- On 2026-12-08, a second empty database named arttechpos_offline_verify_test was created separately (owner arttechpos) because arttechpos_migration_clean_test already contained business/branch fixtures. All 19 migrations applied from empty state; 33 application tables were verified. The PostgreSQL integration test passed 23/23 Rust tests, including signed snapshot verification, tampered payload rejection and device-revocation rejection. Fixture cleanup verified zero POS device and snapshot issue rows. The original clean test database and production data were not modified.
- POS, tax baseline, receipt/return, tax-admin, checkout-fingerprint and offline device migrations were validated against arttechpos_migration_clean_test. PostgreSQL integration covers Manager enrollment, cashier assignment, P-256 challenge proof, signed 24-hour snapshot issuance, no-store headers, one-time challenge replay rejection and device revocation. Rust tests passed 22/22, formatting and Clippy with warnings denied passed; frontend typecheck/lint/build passed and Playwright E2E passed 7/7. Fixture cleanup verified zero test devices, challenges and snapshot issue rows. No production database was modified.

## Authentication and session migration

Migration 20261207000100_harden_refresh_sessions.sql adds a refresh-token family identifier and indexes used by session rotation. Existing rows (if any) are assigned independent families.

Authentication API endpoints:
- POST /api/v1/auth/login
- POST /api/v1/auth/refresh
- POST /api/v1/auth/logout
- GET /api/v1/auth/me
- POST /api/v1/auth/password/change
- POST /api/v1/auth/users/{user_id}/password-reset (requires users.password.reset)

Set AUTH_JWT_SECRET in the ignored local .env file before starting the API.

## Login rate limiting

- 5 attempts per normalized account identifier and 30 attempts per TCP peer IP are allowed per 15-minute window by default; a successful account login clears that account bucket.
- The next attempt is rejected with HTTP 429 and a Retry-After header for 15 minutes.
- Limits are configurable with AUTH_LOGIN_MAX_ATTEMPTS, AUTH_LOGIN_IP_MAX_ATTEMPTS, AUTH_LOGIN_WINDOW_SECONDS and AUTH_LOGIN_LOCKOUT_SECONDS.
- Only SHA-256 bucket keys are persisted; raw usernames and IP addresses are not stored. Old buckets are pruned during subsequent login attempts.
- IP detection uses the TCP peer address. Trust X-Forwarded-For only when the TCP peer matches AUTH_TRUSTED_PROXY_IPS; never trust forwarded headers from arbitrary peers.

- Passwords must contain 12-128 characters. Self-service password changes verify the current password, clear any forced-reset flag, revoke all refresh sessions, clear the browser refresh cookie, and write an audit event.
- Manager password resets require the users.password.reset permission and a 10-500 character audit reason. They revoke all refresh sessions, mark the target account as requiring a password change, and never log or return the password.
- Each access token carries the user's auth_version. Authenticated requests compare it with the current database value; password change and Manager reset increment it in the same transaction as the password update. This immediately invalidates older access tokens, including /me, while refresh sessions are also revoked.


## User administration (migration 005)

- Adds Manager permissions: users.read, users.create, users.update, users.roles.assign.
- Staff endpoints: GET /api/v1/users and /api/v1/users/{user_id}, POST /api/v1/users, PATCH /api/v1/users/{user_id}/status, PUT /api/v1/users/{user_id}/role.
- New accounts are active with password_reset_required = TRUE; create requests accept only the built-in manager and cashier roles.
- Role/status changes invalidate existing access tokens and refresh sessions. Mutations are audited; the last active Manager cannot be deactivated or demoted, and an actor cannot deactivate their own account.


## Business and branch profile (migration 006)

- Manager-only GET/PUT /api/v1/business reads and saves the active business profile and single active branch in one transaction.
- Saves legal name, trading name, 13-digit Thai tax ID, head-office code, registered address, contact details and VAT registration state, plus branch identity/address.
- Currency remains THB. VAT rate and tax-inclusive/exclusive pricing are configured in the later Tax Configuration phase, not on this identity screen.
- Each save writes before/after audit snapshots for both business_profile and branch_profile. First-time setup creates both records atomically.

## Catalogue and inventory authorization
The 20261208000100 migration adds four permissions: `catalogue.read`, `catalogue.manage`, `inventory.read`, and `inventory.manage`. Manager receives all four; Cashier receives read-only catalogue and inventory access. Catalogue API implementation is in `backend/src/app/catalogue.rs`.

## Stock receiving and adjustments (migrations 007-008)

- POST /api/v1/inventory/receipts posts a receipt document and all receipt lines in one transaction. Each line must use an active product-unit mapping with purchase eligibility; entered quantity is validated against that unit's precision and converted exactly to the product base-unit precision.
- Receipt lines preserve entered quantity, unit identity, conversion factor, base quantity and optional entered-unit cost. Stock movements preserve the same unit-conversion snapshot; unit cost on the movement is normalized to base-unit cost.
- POST /api/v1/inventory/adjustments posts a reasoned adjustment document and its stock movements atomically. Negative results require the Manager-only inventory.negative_stock.override permission.
- GET /api/v1/inventory/balances and GET /api/v1/inventory/movements are available to Manager and Cashier. Only Manager can post receipts or adjustments.
- Posted receipts, receipt lines, adjustment headers/lines, and stock movements are immutable. Corrections must use compensating inventory movements; never edit a posted document.
- The first management UI posts one line per document. The API accepts up to 100 distinct product lines per document.
- 2026-12-08 tax baseline validation: migration 014 applied to arttechpos_migration_clean_test; SQLx ledger is 14/14, tax_configuration contains one not_registered/not_applicable version, and its immutable trigger is present. PostgreSQL integration suite passes 20/20. Test fixtures were cleaned and verified absent.
## Receipt, return, void and tax administration (migrations 015-016)

- GET /api/v1/sales/{sale_id} returns the immutable sale, payment, line, business/branch/cashier identity snapshots, and adjustment history. The POS recent-sales list derives its current state from immutable adjustments rather than mutating the posted sale row.
- The receipt print view is explicitly a receipt, not a tax invoice. It shows the business/branch identity captured at checkout, sale lines, payment methods and the non-VAT notice. Historical sales created before snapshot columns existed may not have a complete identity snapshot; they are displayed as unavailable rather than filled from current business details.
- POST /api/v1/sales/{sale_id}/void and POST /api/v1/sales/{sale_id}/refund require sales.refund (Manager only), a 10-500 character reason, a refund method and an idempotency key. Returns validate remaining sold quantity and the original unit/base precision, calculate the refund from the sale-line price, and restore tracked stock through compensating reversal movements.
- Original pos_sale, sale lines and original payments remain immutable. Void/refund headers, return lines, refund tenders, stock movements and audit entries are append-only. Repeated requests with the same idempotency key replay the existing adjustment.
- GET /api/v1/tax/current and POST /api/v1/tax/ require tax.manage (Manager only). A change creates a new immutable version, updates the active business VAT flag and writes an audit record in one transaction. Tax status changes are immediate; backdated and scheduled changes are rejected. If registered is selected, POS checkout is blocked until VAT calculation and compliant tax-document issuance are implemented.
- Current baseline remains not_registered / not_applicable. No VAT is calculated or charged, and the receipt UI does not call the document a tax invoice.
## Offline cashier passkey enrollment

Migration 20261208001100_add_offline_passkey_credentials.sql adds:
- offline_passkey_registration: short-lived, server-side WebAuthn ceremony state bound to one user and assigned device; registration state expires after five minutes and is consumed once.
- offline_passkey_credential: verified WebAuthn credential JSON, globally unique credential ID, user/device binding, and ES256 P-256 public-key coordinates. No authenticator private key is stored.

The WebAuthn relying-party configuration is optional but must be supplied as a pair: WEBAUTHN_RP_ID and WEBAUTHN_RP_ORIGIN. Do not use the localhost values in production. Validation on 2026-12-08: 20/20 migrations applied successfully in arttechpos_offline_verify_test; 35 application tables are present.

## PromptPay QR receiving settings (migration 20261211000300)

- Adds an optional PromptPay receiving mobile number to the active business profile. The API normalizes spaces and hyphens and accepts Thai mobile numbers in the 06x, 08x and 09x ranges.
- GET /api/v1/sales/payment-settings exposes only the receiving mobile number and business display name to users with sales.read, including Cashiers; the full business profile remains Manager-only.
- POS generates a single-use Dynamic PromptPay QR for the exact payment amount. The QR is only a payment instruction; a Cashier must verify the funds in the bank app and explicitly confirm before the existing atomic checkout posts the sale. No bank notification, slip verification, or automatic settlement integration is included.
