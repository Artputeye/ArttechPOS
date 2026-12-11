# Offline Passkey Physical Authenticator Test Matrix

Status: prepared; physical-device execution is pending. No physical authenticator result is inferred from Playwright virtual-authenticator tests.

## Preconditions

- Use an isolated non-production deployment and test database.
- Configure a dedicated test-only P-256 grant signing key and matching frontend pinned public key. Never copy the private key into the frontend or a browser.
- Configure the WebAuthn RP ID and exact HTTPS origin for the test host. The host must be a valid secure context.
- Use a dedicated test cashier, enrolled test device and disposable passkey credentials.
- Confirm the grant scope is exactly `offline.sales.create`, grant expiry is no later than snapshot expiry, and offline checkout remains disabled outside the test branch/build.
- Record browser version, OS build, authenticator model/firmware, transport and whether user verification is PIN, biometric or platform unlock.

## Physical authenticator matrix

| Case | Browser / OS | Authenticator | Expected result | Result |
|---|---|---|---|---|
| P-01 | Chrome stable / Windows 11 | Windows Hello platform authenticator | Registration succeeds; unlock succeeds only after Windows Hello user verification | Not run |
| P-02 | Chrome stable / Windows 11 | USB FIDO2 key with PIN/UV support | Registration succeeds; unlock succeeds after key PIN/user verification | Not run |
| P-03 | Edge stable / Windows 11 | Windows Hello platform authenticator | Registration and unlock succeed with the configured RP ID/origin | Not run |
| P-04 | Edge stable / Windows 11 | USB FIDO2 key with PIN/UV support | Registration and unlock succeed; no password fallback | Not run |
| P-05 | Supported Android browser / Android | Platform passkey | Registration/unlock succeed on the enrolled device when browser/runtime supports the PWA flow | Not run |
| P-06 | Supported iOS browser / iOS | Platform passkey | Registration/unlock succeed only if the deployed browser/PWA supports the required WebAuthn behavior | Not run |
| P-07 | Any supported browser | Authenticator without user-verification capability | Unlock fails closed; no offline session is created | Not run |
| P-08 | Any supported browser | Revoked credential | Unlock or subsequent server ingestion is rejected; no new sale is accepted | Not run |
| P-09 | Any supported browser | Expired grant or expired snapshot | Unlock fails closed; online refresh is required | Not run |
| P-10 | Any supported browser | Different device/browser profile without enrolled device private key | Unlock fails closed even if a synced passkey is available | Not run |

## Procedure for each supported device

1. Sign in as the test cashier and confirm the device is assigned to that cashier.
2. Enroll the device key and register a physical passkey using password reauthentication and the one-time device challenge.
3. Issue and store a signed catalogue snapshot and offline grant. Confirm the frontend trusts the matching key ID/public key.
4. Disconnect network access. Reload the PWA and confirm no previous offline session is restored.
5. Start offline unlock. Confirm the authenticator visibly requests user verification and that dismissing/cancelling it does not unlock.
6. Complete biometric/PIN verification. Confirm the offline session is held only in memory.
7. Reload the PWA again. Confirm a fresh assertion is required.
8. Restore network access and test sync. Confirm the server accepts only a grant-valid, snapshot-current sale and returns a matching durable acknowledgement.
9. Revoke the passkey or device from the server. Confirm new ingestion is rejected after reconnect.
10. Record screenshots/log references without recording credential IDs, private key material, assertions, challenges or session tokens.

## Evidence to record

- Test case ID, date/time and operator.
- OS and browser exact versions.
- Authenticator make/model, firmware and transport (do not record serial numbers).
- RP ID and origin in use (no secrets).
- Registration result, user-verification prompt observed, unlock result, reload behavior, cancellation behavior and sync result.
- Relevant sanitized server response code and test run reference.
- Any accessibility, timeout, recovery or compatibility issue.

## Acceptance criteria

- Every supported physical authenticator requires user verification on every offline unlock.
- Cancellation, missing UV, wrong origin/RP ID, wrong credential, altered challenge/signature, expired grant/snapshot, revoked device/passkey and missing device key all fail closed.
- No password, access/refresh token, WebAuthn assertion, challenge or unlocked session is persisted in IndexedDB.
- A successful sync creates exactly one sale and one durable acknowledgement; an exact retry returns the original acknowledgement.
- Offline checkout remains disabled until all applicable physical tests and the security review are signed off.
