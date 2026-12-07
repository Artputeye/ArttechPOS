# ADR 0003: Payment Methods and Split Tender

- **Status:** Accepted
- **Date:** 2026-12-04
- **Scope:** ArttechPOS v1

## Context

The POS must support common in-store payment channels while remaining usable offline. A single sale may be paid using more than one method. Payment history must be auditable and must not be rewritten to represent refunds. The first release does not include direct payment-provider integrations.

## Decision

### Supported v1 methods

Seed configurable payment-method records for:
1. Cash (CASH)
2. Bank transfer (BANK_TRANSFER)
3. PromptPay QR (PROMPTPAY_QR)
4. Credit/debit card (CARD)
5. E-wallet (E_WALLET)

Methods are master data, not hard-coded UI branches. Authorized settings users may activate/deactivate methods and change their display name/order. Do not delete methods referenced by historical payments; each payment stores method code/name snapshots.

### Split tender and checkout reconciliation

- A sale may contain multiple payment rows, including multiple rows using the same method.
- Each payment row records the amount applied to the sale.
- The sum of confirmed payment amounts must equal the sale grand total before checkout can finalize the sale.
- Partial tenders may exist only while checkout remains in progress; they do not make a completed sale.
- Failed or voided tenders do not count toward the paid total.
- Payment and sale finalization/reconciliation must be atomic in the relevant service transaction.
- For cash, record applied amount, cash received, and change separately; received cash must cover the applied amount and change must reconcile exactly.
- For non-cash methods, record the confirmed amount and an optional external reference. Never store card numbers, CVV, PIN, banking credentials, or payment secrets.

### Offline behavior

- The POS may record a cashier-confirmed payment while offline and persist it with the local sale/outbox transaction.
- Mark its confirmation mode as offline and show that it is awaiting server synchronization.
- The offline confirmation is an operator attestation, not independent bank settlement verification.
- On sync, validate device/user authorization and idempotency; preserve the original cashier and confirmation time.
- Do not claim that an external bank/card/e-wallet settlement was independently verified.

### Refunds and voids

- Refunds are separate immutable records linked to the original payment.
- Cumulative confirmed refunds may not exceed the original confirmed payment amount; enforce this under transaction/row lock.
- A split-tender sale may be refunded through multiple original tender rows.
- Do not edit/delete the original payment to represent a refund.
- External refunds/settlement are manually performed and confirmed by an authorized operator in v1.

### Explicitly out of scope

- Payment gateway integrations and automatic settlement/reconciliation.
- Dynamic QR generation or bank API integration.
- Storage of sensitive card or banking credentials.
- Purchase-side supplier payment workflows beyond the separately defined purchasing scope.

## Consequences

- The payment table directly links each tender to its sale; a separate payment-allocation table is unnecessary for v1.
- payment_method, payment, and payment_refund are specified in the physical schema.
- The frontend must support adding/removing in-progress tender portions and display remaining balance/change clearly.
- Backend validation remains authoritative; client-calculated totals are not trusted.
- Offline records must remain visibly pending until the server acknowledges synchronization.

## Acceptance criteria

1. A sale can be paid entirely with one method.
2. A sale can be split across at least two different methods and reconcile exactly to its grand total.
3. A sale can use the same method in more than one tender row if operationally needed.
4. Cash received/change arithmetic is validated without floating-point calculations.
5. A failed/voided tender does not count as paid.
6. A completed sale cannot have a confirmed tender sum different from its grand total.
7. Offline sale and payment rows are committed atomically with the outbox and sync idempotently.
8. A refund cannot exceed the remaining refundable amount of its original payment.
9. Historical payment method identity remains stable if the method display name is later changed or deactivated.
10. No gateway or external settlement verification is implied by manual confirmation.
