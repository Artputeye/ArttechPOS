$ErrorActionPreference='Stop'
$enc=[Text.Encoding]::UTF8
$p='backend/migrations/README.md'
$s=[IO.File]::ReadAllText($p,$enc)
$anchor='14. 20261208000500_add_non_vat_tax_baseline.sql - append-only non-VAT tax configuration baseline and immutable sale tax-status snapshots.'
$addition=$anchor+[Environment]::NewLine+'15. 20261208000600_add_receipts_returns_tax_admin.sql - receipt identity snapshots, immutable void/refund events, Manager-only sales refunds and tax administration.'+[Environment]::NewLine+'16. 20261208000700_add_sale_unit_precision_snapshots.sql - immutable unit precision snapshots used to validate partial returns without rounding.'
if(-not $s.Contains($anchor)){throw 'Migration 014 entry not found'}
$s=$s.Replace($anchor,$addition)
$old='- Verification after migration 009 reports 13/13 successful SQLx ledger rows, 27 application tables (28 public tables including the SQLx ledger), 8 seeded units, 2 roles, 14 permissions, 1 retail price list and 9 immutable-history triggers. Manager and Cashier each receive sales.read and sales.create.'
$new='- Verification after migration 016 reports 16/16 successful SQLx ledger rows, 31 application tables (32 public tables including the SQLx ledger), 8 seeded units, 2 roles, 16 permissions, 1 retail price list and 13 immutable-history triggers. Manager and Cashier receive sales.read and sales.create; only Manager receives sales.refund and tax.manage.'
if(-not $s.Contains($old)){throw 'Migration validation summary anchor not found'}
$s=$s.Replace($old,$new)
$old='- POS migration validation and the 20-test Rust suite ran against arttechpos_migration_clean_test; fixture cleanup was verified (no business, branch, user, sale, product, receipt or adjustment fixtures remain).'
$new='- POS, tax baseline, receipt/return and tax-admin migrations were validated against arttechpos_migration_clean_test. The 20-test Rust suite covers mixed-unit checkout, receipts, partial/full refunds, voids, idempotency and role restrictions; fixtures are cleaned after the run.'
if(-not $s.Contains($old)){throw 'POS validation summary anchor not found'}
$s=$s.Replace($old,$new)
$s += @'

## Receipt, return, void and tax administration (migrations 015-016)

- GET /api/v1/sales/{sale_id} returns the immutable sale, payment, line, business/branch/cashier identity snapshots, and adjustment history. The POS recent-sales list derives its current state from immutable adjustments rather than mutating the posted sale row.
- The receipt print view is explicitly a receipt, not a tax invoice. It shows the business/branch identity captured at checkout, sale lines, payment methods and the non-VAT notice. Historical sales created before snapshot columns existed may not have a complete identity snapshot; they are displayed as unavailable rather than filled from current business details.
- POST /api/v1/sales/{sale_id}/void and POST /api/v1/sales/{sale_id}/refund require sales.refund (Manager only), a 10-500 character reason, a refund method and an idempotency key. Returns validate remaining sold quantity and the original unit/base precision, calculate the refund from the sale-line price, and restore tracked stock through compensating reversal movements.
- Original pos_sale, sale lines and original payments remain immutable. Void/refund headers, return lines, refund tenders, stock movements and audit entries are append-only. Repeated requests with the same idempotency key replay the existing adjustment.
- GET /api/v1/tax/current and POST /api/v1/tax/ require tax.manage (Manager only). A change creates a new immutable version, updates the active business VAT flag and writes an audit record in one transaction. Tax status changes are immediate; backdated and scheduled changes are rejected. If registered is selected, POS checkout is blocked until VAT calculation and compliant tax-document issuance are implemented.
- Current baseline remains not_registered / not_applicable. No VAT is calculated or charged, and the receipt UI does not call the document a tax invoice.
'@
[IO.File]::WriteAllText($p,$s,[Text.UTF8Encoding]::new($false))
$p='plan.md'
$s=[IO.File]::ReadAllText($p,$enc)
$s=$s.Replace('| 4. Sales & payments | POS checkout, sale items, discounts, payment methods, split payments, returns/voids | Sale totals reconcile; duplicate checkout requests cannot create duplicate sales | In progress - online checkout, stock deduction, split tender and idempotency implemented; discounts, returns/voids and receipt printing remain |','| 4. Sales & payments | POS checkout, sale items, discounts, payment methods, split payments, returns/voids | Sale totals reconcile; duplicate checkout requests cannot create duplicate sales | In progress - checkout, split tender, idempotency, immutable receipt detail, printing, Manager void/refund and stock reversal are implemented; discounts remain |')
$s=$s.Replace('| 6. Tax & documents | Tax engine, tax snapshots, receipts, tax invoices, credit/debit notes, purchase/sales tax reports | Calculation test matrix passes; issued documents are immutable and auditable | In progress - non-VAT baseline recorded; receipt issue/print workflow remains |','| 6. Tax & documents | Tax engine, tax snapshots, receipts, tax invoices, credit/debit notes, purchase/sales tax reports | Calculation test matrix passes; issued documents are immutable and auditable | In progress - immutable non-VAT baseline, receipt printing and Manager tax-version administration are implemented; VAT engine/documents/reports remain gated until VAT registration |')
$s=$s.Replace('- [ ] Add void/refund/return workflows with compensating stock/payment records; never mutate posted sale history.','- [x] Add Manager-only void/refund/return workflows with compensating stock/payment records; never mutate posted sale history.')
$s=$s.Replace('- [ ] Add receipt preview/printing and sales detail view.','- [x] Add receipt detail retrieval, immutable business/branch/cashier snapshots and printable non-VAT receipt.')
$s=$s.Replace('- [ ] Add receipt detail retrieval and a printable receipt clearly labeled as a receipt, not a tax invoice.','- [x] Add receipt detail retrieval and a printable receipt clearly labeled as a receipt, not a tax invoice.')
$s=$s.Replace('- [ ] Add Manager-controlled tax configuration transition workflow. VAT registration must require a new effective-dated version and must never rewrite historical sales.','- [x] Add Manager-controlled append-only tax configuration versioning, audit reason and synchronized business VAT status. Changes are immediate; backdated/scheduled changes are rejected. VAT activation blocks checkout until the VAT engine is ready.')
$s=$s.Replace('The current implementation does not issue a VAT tax invoice, abbreviated tax invoice, debit note or credit note. It only records a non-VAT sale and will support a receipt. The tax configuration history is append-only; future VAT activation must create a new version rather than editing the current or historical row.','The current implementation does not issue a VAT tax invoice, abbreviated tax invoice, debit note or credit note. It records non-VAT sales and prints a receipt only. Tax configuration history is append-only; future VAT activation creates a new version and blocks checkout until VAT calculations and compliant documents are implemented.')
$s += @'

### Receipt, return and tax administration implementation (2026-12-08)

- [x] Add immutable checkout snapshots for business legal/trade name, tax ID, address, branch and cashier identity.
- [x] Add receipt detail API and print layout with a clear non-VAT receipt notice; old sales without snapshots are not retroactively populated from current identity.
- [x] Add Manager-only full void and partial/full item refund with reason, tender method, idempotency, quantity/precision checks, immutable adjustment records and compensating stock movements.
- [x] Derive recent-sale state from adjustment history without changing immutable posted sale headers.
- [x] Add Manager-only tax status view/change, append-only versioning, audit reason and protection against retroactive/scheduled effective dates.
- [ ] Validate the actual registered business identity, branch details and receipt numbering before production use.
- [ ] Have a qualified Thai tax professional review the receipt format and business-specific receipt obligations before production activation.
- [ ] Implement VAT rates, inclusive/exclusive calculation, compliant tax invoices, credit/debit notes and tax reports only after VAT registration is confirmed.
'@
[IO.File]::WriteAllText($p,$s,[Text.UTF8Encoding]::new($false))
$p='struc.md'
$s=[IO.File]::ReadAllText($p,$enc)
$s=$s.Replace('- Offline checkout, discounts, tax calculation, refunds/voids and receipt printing are not implemented yet.','- Offline checkout, discounts and VAT calculation are not implemented yet. Receipt detail/printing and Manager void/refund are implemented as immutable compensating records.')
$s += @'

## POS receipt, return and tax administration (migrations 015-016)

- backend/src/app/sales_adjustments.rs adds GET /api/v1/sales/{sale_id}, POST /{sale_id}/void, and POST /{sale_id}/refund, merged into the sales router.
- Receipt detail includes immutable business/branch/cashier snapshots captured at checkout, line snapshots, original tenders and adjustment history. Pre-snapshot sales return nullable identity fields and are not backfilled from today's profile.
- The print view is explicitly a receipt, not a VAT tax invoice. It includes the non-VAT notice and hides the rest of the application when printing.
- pos_sale, pos_sale_item, and original payment rows remain immutable. pos_sale_adjustment, adjustment items and refund payments are append-only; recent sale status is derived from this ledger.
- Manager-only sales.refund controls full void and partial/full item returns. Idempotency keys, unique line inputs, remaining-quantity checks and entered/base precision snapshots prevent duplicate or invalid returns. Tracked stock is restored by positive reversal movements.
- backend/src/app/tax.rs exposes GET /api/v1/tax/current and POST /api/v1/tax/, guarded by Manager-only tax.manage. Each change creates a new immutable version, updates business_profile.vat_registered and appends an audit record atomically. Changes take effect immediately; backdated/scheduled changes are rejected.
- When VAT registration is switched to registered, checkout is blocked until the VAT calculation and compliant tax-document workflow is implemented. The current baseline remains not_registered / not_applicable.
- Migration 20261208000600 adds receipt identity snapshots, immutable adjustment/refund tables and Manager permissions; migration 20261208000700 adds sale-line unit precision snapshots for exact returns.
'@
[IO.File]::WriteAllText($p,$s,[Text.UTF8Encoding]::new($false))
