# ADR 0009: Secure offline cashier reauthentication

- Status: Accepted; passkey enrollment foundation implemented, offline verification pending
- Date: 2026-12-08
- Decision owners: Business owner and project implementation

## Context

A POS device is assigned to a cashier and holds a non-extractable browser P-256 key. That key proves possession of the enrolled browser key, but it does not prove that the assigned cashier is physically present or has reauthenticated. Browser JavaScript can invoke a stored CryptoKey while the origin is executing, and IndexedDB data can be copied or modified by someone with sufficient access to the device profile.

A locally stored password, password hash, password-equivalent verifier, bearer token or refresh token would create an offline credential that could be copied and attacked or replayed. A browser-only attempt counter is not a reliable security boundary because local storage can be reset or rolled back.

## Decisions

1. Do not store passwords, password hashes, password-equivalent verifiers, access tokens or refresh tokens in IndexedDB for offline authentication.
2. The existing P-256 device key is device proof-of-possession only. It must not be treated as proof of cashier presence or user verification.
3. Offline cashier reauthentication must use WebAuthn with user verification required, cryptographically bound to the enrolled device and assigned user. The server verifies registration and binds the credential to the user/device record before issuing any offline authorization grant.
4. Passkeys may be synchronised or roam between devices. Therefore the offline design must require both the registered passkey assertion and the enrolled browser device-key proof; a passkey alone does not authorize a sale on another enrolled device.
5. The initial offline verifier supports ES256 on P-256 only. Unsupported credential algorithms are rejected at registration rather than silently accepted without a compatible local verifier.
6. If the browser/platform cannot provide the required authenticator capability, that device remains online-only. Do not silently fall back to a local PIN or stored password verifier.
7. Any offline authorization grant must be signed by the server with an asymmetric signing key whose public key can be verified offline. It must be narrowly scoped to the assigned user/device, expire no later than the signed catalogue snapshot, and be rejected after server-side device or passkey revocation on synchronization.
8. Offline checkout remains disabled until offline reauthentication, signed-grant verification and server-side snapshot validation are integrated into the same sale-ingestion transaction, with acknowledgement and reconciliation coverage.

## Implemented foundation

- webauthn-rs 0.6.2 is used for server-side WebAuthn ceremonies.
- Registration requires the authenticated user's current password again. The password is verified in memory and is not persisted by the passkey flow.
- Before issuing WebAuthn options, the server verifies and consumes a one-time P-256 signature from the enrolled browser device key. The WebAuthn registration ceremony is then persisted server-side in offline_passkey_registration, expires after five minutes, and is bound to the authenticated user and assigned active device.
- The WebAuthn library requests required user verification and validates the browser origin, RP ID, challenge and authenticator response.
- Verified credentials are stored in offline_passkey_credential. The database stores the credential object and ES256 P-256 public-key coordinates only; no authenticator private key or password is stored.
- Authenticated assigned users can list and revoke their own device passkeys through the API. The cashier UI currently exposes passkey registration.
- WEBAUTHN_RP_ID and WEBAUTHN_RP_ORIGIN must be configured together. The local development example uses localhost and http://localhost:5173; production must use the exact HTTPS origin and RP ID.

## Not yet implemented

- Local browser-side verification of WebAuthn assertions against the registered P-256 public key.
- A server-issued asymmetric signed offline authorization grant and its expiry/scope/revocation model.
- Offline reauthentication state, retry limits that resist local rollback, and authenticator-loss/recovery UI.
- Passkey registration and revocation end-to-end browser tests using a real or standards-conformant virtual authenticator.
- Offline sale event ingestion, idempotent acknowledgement, retry/backoff and reconciliation.

The new POST /api/v1/offline/snapshots/verify endpoint remains online-only. It validates the HMAC, persisted payload hash, server timestamps, user/device binding and current device revocation state. It is not a browser-verifiable offline signature or a sale-ingestion endpoint.

## Consequences

- Passkey enrollment is a prerequisite foundation, not a completed offline reauthentication system.
- Offline checkout, offline tax-document issuance and offline Manager oversell remain blocked.
- No access token, refresh token, password or password hash may be placed in IndexedDB as part of this work.
