# ADR 0007: Authentication and role-based authorization

- Status: Accepted
- Date: 2026-12-07

## Context

ArttechPOS needs authenticated staff access for the single-branch POS while retaining offline-capable browser workflows. Authorization must be enforced by the API, not inferred from client-side visibility or untrusted claims.

## Decisions

- Passwords are stored only as Argon2id password hashes with per-password random salts.
- Access tokens are short-lived JWTs signed with HS256 using an environment-provided secret of at least 32 bytes. Tokens contain identity and token metadata only; role and permission decisions are read from PostgreSQL.
- Refresh tokens are cryptographically random opaque values. Only SHA-256 digests are stored. Refresh tokens rotate on use and belong to a session family.
- Revoking a refresh token prevents future refreshes. A later hardening step will add family-wide revocation on reuse detection and account/session administration.
- Roles and permissions are stored in role/user mapping tables. Backend permission checks query current active user assignments on every authorization decision.
- Initial manager creation is a one-time bootstrap command. It refuses to run if any user already exists and never prints the password.
- Successful initial login and manager bootstrap are written to the append-only audit log.
- The API exposes login, refresh, logout and current-user endpoints under /api/v1/auth.

## Security boundaries

- Never commit .env, JWT secrets, plaintext passwords, or tokens.
- Do not put permissions in long-lived client-controlled state or treat frontend route guards as authorization.
- Use HTTPS outside local development.
- Do not store refresh tokens in browser localStorage. The eventual PWA integration should use a carefully scoped secure cookie or another reviewed storage design; offline operation must not silently weaken server authorization.
- The current API token flow is an online authentication foundation. Offline device identity and queued command authorization require a separate device/session design before enabling offline privileged actions.

## Follow-up

- Add family-wide refresh-token reuse detection and session revocation UI.
- Add login throttling and password reset/change flows.
- Integrate the PWA with a reviewed refresh-token storage strategy and permission-aware route guards.
- Add database-backed authorization integration tests.
