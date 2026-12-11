# ADR 0010: Offline WebAuthn assertion and authorization grant

- Status: Partially implemented; offline checkout remains disabled
- Date: 2026-12-09
- Related: ADR 0008 (offline POS safety gates), ADR 0009 (cashier reauthentication)

## Context

Passkey registration, server-side signed-grant issuance code, browser-side grant verification and the local WebAuthn assertion unlock flow are implemented. The API has not yet been exercised with a configured production-format signing key. IndexedDB is mutable and can be copied or restored; it must not be treated as a trusted clock, secure counter, or tamper-proof source of consumed challenges.

A local assertion must prove user verification at the time of each offline cashier unlock. A cached grant must prove that the server previously authorized this exact user, device, passkey and catalogue snapshot.

## Proposed protocol

1. The server issues a short-lived, versioned offline authorization grant only while online and authenticated. It is bound to one active assigned user, one enrolled device, one active passkey credential, and one persisted unexpired catalogue snapshot.
2. The grant contains the passkey credential ID and ES256 P-256 public key, the enrolled device public key, WebAuthn RP ID and exact origin, snapshot ID and payload hash, issue/expiry timestamps, and an explicit least-privilege scope limited to ordinary sale creation. Manager negative-stock override, tax-document issuance and administration are excluded.
3. The grant expires no later than the associated catalogue snapshot. It is signed with a dedicated server ECDSA P-256 key, separate from AUTH_JWT_SECRET. The private key is server-only; the matching public verification key is pinned in the frontend build configuration. Include a key ID and define a rotation procedure before production.
4. At each offline unlock, the browser generates a fresh cryptographically random 32-byte challenge in memory and calls navigator.credentials.get with userVerification='required' and the grant's credential ID. The challenge is never persisted. This makes a captured assertion unusable for a later unlock because the later attempt uses a different challenge.
5. The browser verifies the server grant signature, then verifies the WebAuthn assertion locally: type, challenge, exact origin, cross-origin status, RP ID hash, user-presence and user-verification flags, credential ID, and ES256 signature over authenticatorData || SHA-256(clientDataJSON). DER ECDSA signatures from the authenticator must be converted and validated as P-256 signatures before WebCrypto verification.
6. The enrolled browser device key separately signs a domain-separated message containing the fresh challenge and grant/user/device identifiers. Both the passkey assertion and device proof must validate before the UI enters an in-memory offline cashier session.
7. No password, password hash, access token, refresh token, WebAuthn assertion, reusable challenge, or successful offline session is persisted in IndexedDB. Reloading the app requires a new user-verifying assertion.
8. Local retry counters are UX signals only, not security boundaries. User-verification enforcement must come from the authenticator; there is no PIN/password fallback.
9. When queued sales reconnect, the server validates the original grant signature and database grant record, exact snapshot issue record/hash and expiry, current device/passkey revocation, cashier authorization, idempotency and stock rules inside the same ingestion transaction. Revoked or invalid events are rejected/quarantined with explicit acknowledgement; they are never silently discarded.

## Security properties and limitations

- IndexedDB rollback is not used as an authentication or replay-prevention control. Fresh challenges are generated for every assertion and held only in memory.
- A copied grant alone is insufficient: the grant is bound to a device and passkey, and each unlock requires a fresh WebAuthn assertion with user verification plus the enrolled device-key signature.
- The protocol assumes the trusted application origin and browser runtime are not compromised. A same-origin script compromise can bypass client-side policy and is outside what a browser-only PWA can reliably prevent.
- Revocation cannot be observed while disconnected. The server must re-check current revocation and authorization when accepting queued events; offline activity remains provisional until acknowledged.
- A synced passkey is not by itself a device binding. The enrolled device key is an additional proof, and device assignment/revocation remains server-controlled.
- Authenticator loss, unsupported platform authenticators, expired grants/snapshots, missing device keys, invalid signatures, and unsupported algorithms fail closed and require online recovery.

## Implementation sequence

1. Add dedicated signing-key configuration, key ID, grant persistence, issuance API, and signature test vectors.
2. Add a browser-verifiable grant format and pinned public key configuration.
3. Implement pure local WebAuthn assertion verification with positive and tamper/replay test vectors.
4. Integrate fresh challenge generation, required user verification and enrolled-device proof into the offline unlock UI.
5. Add standards-conformant virtual-authenticator browser tests for registration, successful unlock, wrong origin, wrong RP ID, missing UV, altered challenge, wrong credential, altered signature, expired grant and device/passkey revocation.
6. Only after those pass, implement idempotent offline sale ingestion and reconciliation. Keep offline checkout disabled until ingestion and acknowledgement tests pass.

## Current implementation status (2026-12-09)

- Implemented: dedicated P-256 signing-key configuration and key ID, persisted grants, issuance API, exact signed-payload envelope, and a SHA-384 SQLx migration applied to the isolated verification database.
- Implemented: browser-pinned public-key lookup through `VITE_OFFLINE_GRANT_PUBLIC_KEYS`; WebCrypto verification of the exact server-signed bytes; user/device/scope/lifetime checks; and snapshot payload-hash binding.
- Implemented: an unlock UI that obtains a fresh 32-byte in-memory challenge, starts `navigator.credentials.get` directly from the user gesture with required UV, verifies client data, RP ID hash, UP+UV flags, credential ID and ES256 signature, and checks a domain-separated device proof against the device public key embedded in the signed grant.
- Implemented: Dexie v4 persistence for signed grant envelopes. Neither challenges, assertions, tokens nor successful unlock state are stored. Successful unlock exists only in component memory.
- Verified by Playwright: signed-grant acceptance, modified-claims rejection, snapshot-payload tamper rejection, and a Chromium virtual authenticator completing a fresh user-verified assertion through the local verifier.
- Verified in the isolated API integration test: grant issuance, exact signed payload persistence, user/device/passkey/snapshot binding, and rejection after passkey revocation, using test-only signing material.
- Verified by Playwright: positive virtual-authenticator unlock and negative assertions for missing UV, wrong credential, altered challenge/signature, wrong origin, cross-origin assertion and wrong RP ID.
- Verified: grant expiry and sale-ingestion/reconciliation API paths, including recovery of an exact previously accepted acknowledgement after grant expiry while rejecting new events.
- Pending: physical authenticator/browser matrix, recovery UX, production key custody/rotation runbook, and explicit in-memory unlock expiry/idle-lock enforcement before checkout integration. Offline checkout remains disabled.

## Consequences

This is a PWA-compatible design with explicit limits, not a claim of hardware-backed anti-rollback protection. The grant and assertion layers must be complete and tested before any offline sale can be committed.
