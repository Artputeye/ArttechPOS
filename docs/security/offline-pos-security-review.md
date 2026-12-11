# Offline POS Security Review

- Review type: engineering code review and automated-test review
- Status: code-level review in progress; physical authenticator validation pending
- Scope: offline passkey registration/unlock, signed grants, device proofs, catalogue snapshots, sale ingestion, idempotency and acknowledgement recovery
- Environment: isolated `arttechpos_offline_verify_test` only; no Production database used

## Controls reviewed

- Passkey registration requires an authenticated cashier, permission to manage offline access, current-password reauthentication, an assigned active device, and a one-time device-key challenge.
- Registration ceremonies are bound to user/device, expire after five minutes, are consumed once, and are verified by the WebAuthn relying-party library. Only ES256 P-256 credentials are stored for this offline protocol.
- Offline grants are signed with a dedicated P-256 key, carry a key ID, bind user/device/passkey/snapshot, and have a single `offline.sales.create` scope. Grant lifetime is capped at 12 hours and at snapshot expiry.
- Browser unlock requires a fresh random challenge, `userVerification: required`, exact origin, RP ID hash, UP+UV flags, credential ID, ES256 assertion signature, and a separate enrolled-device proof. Successful unlock state is held in component memory.
- Ingestion verifies the exact signed grant and device proof, then revalidates user status, password-reset state, permission, device assignment/revocation, passkey status, snapshot hash/expiry and current catalogue/tax facts under database row locks.
- The server supplies authoritative price, unit conversion, stock and tax data. Offline ingestion cannot use the Manager negative-stock override.
- Sale, stock movement and durable acknowledgement are committed in one transaction. Event ID and payload hash protect idempotency; changed payload reuse conflicts.
- The service worker caches the application shell only; API and health routes are not cached.

## Finding addressed

### SR-01 — Lost acknowledgement could not be recovered after grant expiry

**Impact:** A sale could already be committed on the server while the response was lost. If the device retried after the grant expired, the server rejected the retry before checking the durable acknowledgement. The local event could remain unresolved even though the server had already created the sale.

**Change:** The API now checks for an exact prior event (same device, user, grant and canonical payload hash) before enforcing the expiry rule for new ingestion. It returns the original acknowledgement with `idempotent_replay=true` only for that exact previously accepted event. A different/new event using the expired grant is still rejected before any sale write.

**Verification:** The isolated API integration test issues a short-lived grant, accepts one sale while valid, waits beyond expiry, recovers the same acknowledgement on exact retry, confirms exactly one durable ingestion row, then verifies a new event with the expired grant receives HTTP 403 and creates no acknowledgement.

## Automated verification

- Playwright WebAuthn negative-path coverage includes missing UV, wrong credential, altered challenge, altered signature, wrong origin, cross-origin assertion and wrong RP ID.
- Virtual authenticator positive-path test verifies a fresh user-verified assertion.
- Browser sync E2E covers retry after transient server failure, no bearer token on sync, device signature, matching acknowledgement and local synced/acknowledged transition.
- Verified: TypeScript typecheck and Oxlint pass with zero warnings and zero errors; the production frontend build succeeds.
- The production frontend build has a non-fatal chunk-size warning; this is a performance follow-up, not an authentication bypass finding.

## Residual risks and release gates

1. **Physical authenticators not yet tested.** Complete `docs/testing/offline-passkey-physical-test-matrix.md` on actual Windows Hello and supported FIDO2 hardware, then the applicable mobile platforms. Virtual authenticators do not substitute for hardware validation.
2. **Same-origin compromise.** A malicious same-origin script can interact with IndexedDB and invoke a non-extractable browser device key. The protocol assumes the trusted application origin/runtime is not compromised. Production CSP, dependency review, XSS prevention and secure deployment review remain required.
3. **Offline revocation delay.** A disconnected device cannot learn that a user, device or passkey was revoked. Queued sales remain provisional until the server accepts them; rejected events must be retained for explicit reconciliation.
4. **Browser key storage is not hardware attestation.** A non-extractable WebCrypto key in IndexedDB is a browser-profile-bound signing key, not proof of a hardware-backed key. Device loss/profile compromise remains a recovery and revocation concern.
5. **Production key operations are not signed off.** Keep the dedicated grant private key in server-side secret storage, pin only public coordinates in the frontend, and document key rotation/revocation before production issuance.
6. **Unlock session expiry/idle policy must be enforced before checkout UI integration.** The offline checkout UI remains disabled; do not treat the current in-memory device-unlocked indicator as an authorization boundary for sale creation.
7. **No external penetration test or formal security certification has been performed.** This document records an engineering review, not a certification.

## Release decision

Offline checkout remains **disabled** until physical authenticator testing, production key operations, idle/expiry enforcement, security review sign-off and final end-to-end reconciliation tests are complete.
