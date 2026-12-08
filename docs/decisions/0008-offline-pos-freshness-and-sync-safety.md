# ADR 0008: Offline POS freshness and synchronization safety gates

- Status: Accepted
- Date: 2026-12-08
- Decision owners: Business owner and project implementation

## Context

The POS must continue to display operational catalogue information during an internet outage and eventually support local-first checkout. Offline prices, stock and cashier identity can become stale or be manipulated if the browser is treated as authoritative.

## Decisions

1. The maximum permitted age of a cached catalogue snapshot is 24 hours. Expired catalogue data is not eligible for offline checkout.
2. Dexie/IndexedDB is the browser-local persistence layer. A future offline sale and its outbox event must be committed in one IndexedDB transaction.
3. The Service Worker may cache only the application shell and static assets. It must not cache API, authentication, stock or sales responses.
4. The central PostgreSQL server remains authoritative for accepted sales, current prices, stock and permissions.
5. Offline checkout remains disabled until all of the following are implemented and tested:
   - Manager-controlled device enrollment/revocation, assigned staff ownership and a P-256 proof-of-possession key.
   - Server-issued HMAC-signed catalogue/price snapshots bound to the authenticated user and enrolled device, with a server-issued 24-hour expiry and persisted issue hash.
   - Secure offline cashier reauthentication without persisting bearer or refresh tokens in IndexedDB.
   - Idempotent event ingestion that verifies snapshot signature, persisted issue record, device status and expiry; explicit server acknowledgement and reconciliation.
6. Offline overselling is blocked initially. A future Manager negative-stock override must use a signed, expiring Manager grant bound to the enrolled device and the specific authorization scope.
7. Tax documents requiring controlled numbering remain online-only unless a separate legally reviewed preallocation design is approved.

## Consequences

- Cached catalogue data is display-only in the current implementation; online checkout continues to recalculate and validate prices and stock on the server.
- Device proof uses a browser-generated non-extractable P-256 private key. The server issues a random 32-byte challenge that expires in two minutes and is single-use; only public coordinates are stored server-side.
- Snapshot HMAC uses a domain-separated key derived from AUTH_JWT_SECRET. Secret rotation invalidates outstanding snapshots. Device, challenge and snapshot HTTP responses are no-store.
- The 24-hour browser cache expiry is a freshness/UI rule, not a security proof. The server must verify the HMAC, persisted issue hash, device status and signed expiry before any future offline sale can be accepted. Local cache rejects observed clock rollback but is not a trusted clock.
- Offline checkout must not be enabled merely because the PWA shell or local outbox exists.
- New checkout idempotency keys are bound to a SHA-256 fingerprint of the normalized request payload; reuse with a different payload returns HTTP 409.
