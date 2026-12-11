# ADR 0011: Idempotent Offline Sale Ingestion and Reconciliation

- Status: Partially implemented; offline checkout remains disabled
- Date: 2026-12-09
- Depends on: ADR 0010 (Offline WebAuthn Authorization Grants)

## Context

The original POST /api/v1/sync/sales route delegated directly to online checkout and relied on a bearer session. It has since been replaced with a grant-only ingestion boundary that verifies the signed grant and device proof, revalidates persisted authorization state, and records the sale plus acknowledgement transactionally. The browser checkout workflow remains disabled pending the remaining verification and physical-authenticator review.

Offline sales must be accepted only after the browser has locally unlocked a short-lived, server-signed grant with user verification. No bearer/refresh token, WebAuthn challenge/assertion, or successful unlock session is persisted in IndexedDB.

## Contract

1. An offline event carries a stable `offline_sale_id`, the exact checkout payload, the signed grant envelope, and a device signature. The client never supplies trusted prices, tax, stock, product descriptions, conversion factors, or sale totals.
2. The server verifies the grant signature with the configured/pinned key ID, then compares the exact signed payload hash and claims with the persisted grant row. It also checks grant revocation/expiry, active assigned device, current passkey credential status, active user status, exact user/device/snapshot binding, snapshot expiry/hash, and the sole `offline.sales.create` scope.
3. Device proof is an ECDSA P-256 signature over ARTTECHPOS-OFFLINE-SALE-V1\n{grant_id}\n{offline_sale_id}\n{base64url(SHA-256(payload_bytes))}. Payload bytes use compact JSON in CheckoutInput field order (idempotency_key, lines, payments, occurred_at); line fields are product_unit_id, quantity; payment fields are method, amount, amount_received (serialize absent optional amount_received as JSON null). Values are normalized with the same trim/lowercase rules as checkout before the device signs. occurred_at is normalized to UTC RFC3339 with exactly millisecond precision (JavaScript toISOString format) to match Chrono serialization. The server verifies it with the currently enrolled device public key.
4. Validation and sale creation happen in one PostgreSQL transaction. The transaction re-checks revocation and authorization under row locks, locks the idempotency identity, and records the sale plus acknowledgement atomically.
5. Idempotency is scoped to the enrolled device and `offline_sale_id`. Same event ID and same canonical payload returns the original acknowledgement. Same event ID with changed payload returns HTTP 409. A second device cannot replay the event as its own.
6. The acknowledgement is durable and includes the event ID, accepted state, server sale ID/receipt number, server timestamp, and idempotent_replay indicator. The client marks an event synced only after receiving a valid acknowledgement matching its event ID.
7. Retry uses exponential backoff with jitter for network/5xx/429 failures. Definitive authorization, expiry, payload, price, stock, and validation conflicts are retained locally as blocked/reconciliation-required; never silently discard a queued sale.
8. Current catalogue data is only a signed display snapshot. At ingestion the server remains authoritative for active product/unit, current price, VAT configuration, payment validation, stock and conversion rules. A stale-price or insufficient-stock conflict is not silently repriced or auto-approved; it requires explicit reconciliation.
9. Offline ingestion is ordinary cashier sale creation only. Manager negative-stock override, tax-document numbering, refunds, voids, and administrative actions remain online-only.

## Reconciliation semantics

- Accepted: server committed sale and durable acknowledgement in the same transaction.
- Duplicate accepted: return the original sale/receipt acknowledgement with idempotent_replay=true; do not decrement stock again.
- Event ID reused with different payload: conflict; preserve local event for investigation.
- Grant/device/passkey/user revoked or expired, snapshot expired, or permission no longer valid: reject; preserve event as blocked.
- Current price/unit/product/stock differs from the offline snapshot: reject for explicit cashier/Manager review; do not trust client-supplied snapshot values.
- Transient server/network failure: retry with bounded exponential backoff and jitter; retain event.

## Required verification before enabling offline checkout

- Concurrent duplicate delivery creates one sale and one stock decrement.
- Same event ID with modified payload is rejected.
- Revoked device, grant, passkey, inactive user, expired grant/snapshot, wrong scope, invalid grant signature and invalid device signature are rejected.
- Current price, product/unit state, stock and VAT changes are reconciled safely.
- Transaction rollback leaves neither a posted sale nor an accepted receipt without the other.
- Browser tests prove pending events survive reload, retries obey backoff, only matching acknowledgements mark sales synced, and blocked events remain visible.
- Test with a physical authenticator and real supported browsers, then complete a security review.

Offline checkout remains disabled until all checks pass.


## Implementation status

- Implemented: shared checkout transaction helper, grant/device-proof-only ingestion API, database revalidation with row locks, server-authoritative pricing and stock, device-scoped idempotency, durable acknowledgements and replay indication.
- Implemented: persist the exact signed catalogue snapshot JSON and VAT-registration metadata. Before writes, ingestion compares every sold product/unit identity, sellable state, precision, conversion factor, current price and business VAT-registration state with the issued snapshot; missing or changed values fail closed with HTTP 409.
- Implemented: IndexedDB sync coordinator with device-scoped queue claiming, retry/backoff, acknowledgement matching, and blocked-event retention. It is not connected to an offline checkout UI yet.
- Verified in the isolated API integration test: valid ingestion, concurrent duplicate delivery, durable replay, changed-payload conflict, invalid device proof, revoked passkey/device/grant rejection, inactive-user rejection, expired-snapshot rejection, cashier oversell rejection, and no acknowledgement/stock change after a stock conflict.
- Injected a database trigger failure during durable acknowledgement insertion; verified that the sale row, stock balance/movement and acknowledgement all roll back together.
- Verified in browser E2E: transient retry, no bearer token sent to the sync endpoint, matching acknowledgement, and local sale/outbox state transition.
- Verified: stale price, case-to-base conversion, product identity and business VAT-registration changes return HTTP 409 without creating a sale or durable acknowledgement.
- Verified: a genuinely expired signed and persisted grant cannot authorize a new sale. The integration test issues a grant from a 3-second snapshot and confirms HTTP 403 with no acknowledgement after expiry.
- Verified: if a sale was accepted before expiry but its acknowledgement was lost, an exact retry after expiry returns the original acknowledgement with idempotent_replay=true; a new event using that expired grant is still rejected. The test confirms exactly one durable ingestion row.
- Still required: real physical authenticator/browser matrix, production key custody/rotation runbook, unlock-session expiry/idle-lock enforcement, and final security sign-off.
