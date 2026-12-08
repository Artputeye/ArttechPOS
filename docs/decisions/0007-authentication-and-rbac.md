# ADR 0007: Authentication and role-based authorization

- Status: Accepted
- Date: 2026-12-07

## Context

ArttechPOS needs authenticated staff access for the single-branch POS while retaining offline-capable browser workflows. Authorization must be enforced by the API, not inferred from client-side visibility or untrusted claims.

## Decisions

- Passwords are stored only as Argon2id password hashes with per-password random salts.
- Access tokens are short-lived JWTs signed with HS256 using an environment-provided secret of at least 32 bytes. Tokens contain identity and token metadata only; role and permission decisions are read from PostgreSQL.
- Refresh tokens are cryptographically random opaque values. Only SHA-256 digests are stored in PostgreSQL.
- Refresh tokens rotate on use and belong to a session family. Reuse of an already-revoked token revokes every token in that family.
- Refresh tokens are returned only as HttpOnly, SameSite=Strict cookies scoped to /api/v1/auth. The Secure attribute is controlled by AUTH_COOKIE_SECURE and must be enabled behind HTTPS in production.
- Refresh and logout requests require both the browser Origin header and the X-ArttechPOS-Request: 1 marker. The API does not enable permissive cross-origin access; any future CORS configuration must use an explicit trusted-origin allowlist.
- Access tokens are returned in the login/refresh JSON response and held in frontend memory only. They are not persisted to localStorage or sessionStorage.
- The frontend uses a same-origin /api Vite development proxy. Production hosting must reverse-proxy /api to the backend on the same origin.
- Roles and permissions are stored in role/user mapping tables. Backend permission checks query current active user assignments on every authorization decision. Frontend visibility is only a usability aid, never an authorization boundary.
- Initial manager creation is a one-time bootstrap command. It refuses to run if any user already exists and never prints the password.
- Successful initial login and manager bootstrap are written to the append-only audit log.
- The API exposes login, refresh, logout, current-user, self-service password change, and Manager-assisted password reset endpoints under /api/v1/auth.
- Passwords must contain 12-128 characters. A self-service change verifies the current password and revokes every refresh session. Manager resets require the users.password.reset permission and an audit reason, revoke all refresh sessions, and force the target user to choose a new password at next sign-in. The shared permission helper denies privileged API operations until the user completes that change.\n- Every access token includes a per-user auth_version. The API compares it with the current PostgreSQL value on authenticated endpoints; password changes and Manager resets increment it in the same transaction, invalidating all previously issued access tokens immediately.
- Login attempts are throttled using persistent PostgreSQL buckets keyed by SHA-256 digests of normalized account identifiers and TCP peer IP addresses. Defaults are 5/account and 30/IP per 15 minutes, followed by a 15-minute lockout and HTTP 429 Retry-After.
- Login IP throttling uses the TCP peer address by default. Forwarded client addresses are considered only when that peer matches AUTH_TRUSTED_PROXY_IPS; X-Forwarded-For is walked right-to-left across trusted proxy hops. Invalid/oversized chains fall back to the TCP peer. RFC Forwarded and arbitrary forwarded headers are not trusted.

## Security boundaries

- Never commit .env, JWT secrets, plaintext passwords, or tokens.
- Do not put permissions in long-lived client-controlled state or treat frontend route guards as authorization.
- Use HTTPS outside local development and set AUTH_COOKIE_SECURE=true.
- Do not store refresh tokens in browser localStorage, sessionStorage, IndexedDB, or application-managed JavaScript state.
- The current API token flow is an online authentication foundation. Offline device identity and queued command authorization require a separate device/session design before enabling offline privileged actions.
- A same-origin deployment is required for the cookie-based refresh flow. Do not enable wildcard CORS or reflect arbitrary origins.

## Follow-up

- Configure AUTH_TRUSTED_PROXY_IPS with the exact proxy IPs/CIDRs before deploying behind a reverse proxy. Keep it empty for direct access; never trust arbitrary forwarded headers.
- Add user account administration (list/create/activate/deactivate and controlled role assignment).
- Build permission-aware routes and protected business modules as those modules are implemented.
- Design offline device identity and local authorization boundaries before enabling offline sales or privileged actions.
