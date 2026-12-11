# ADR 0012: Local Server with Multiple LAN POS Clients

- Status: Accepted
- Date: 2026-12-10
- Supersedes the local-first/offline-checkout operating direction for normal v1 sales.

## Context

The business will run one computer as the application server and PostgreSQL host. That same computer may also be used as a POS terminal. Additional POS computers/tablets will connect through the store LAN. The user explicitly prefers a simple Username/Password login and does not want passkey, WebAuthn, or complex offline authorization.

## Decision

1. Run one Rust/Axum backend and one PostgreSQL database on the server computer.
2. Serve the React web application from the same origin as the API in production. During development, Vite listens on `0.0.0.0:5173` and proxies `/api` and `/health` to the backend on port `8080`.
3. Other POS clients open `http://<server-LAN-IP>` (production) or the Vite development URL on the LAN (development).
4. All clients use the existing Username/Password login, HttpOnly refresh cookie, in-memory access token, and backend role/permission checks.
5. Every checkout is submitted directly to the server API and committed to PostgreSQL. Stock is shared centrally; database transactions and idempotency protect concurrent and repeated requests.
6. PostgreSQL is not exposed to client devices. It remains reachable only by the backend on the server computer.
7. Internet connectivity is not a dependency for in-store checkout while the server and LAN remain operational.
8. If the server computer or LAN is unavailable, client checkout is unavailable. The v1 solution does not attempt local checkout on every client or later sale synchronization.
9. Keep offline device/passkey/grant/sync implementation out of the normal POS UI and checkout path. Existing code and migrations are retained as dormant history until a separately approved cleanup; no offline enrollment is required.

## Operational requirements

- Give the server a reserved/static LAN IP so client bookmarks do not change.
- Permit only the application web port through the server firewall for the store LAN.
- Keep PostgreSQL bound to localhost; never open port 5432 to POS clients.
- Use a UPS and scheduled PostgreSQL backups. Test restore before production activation.
- Production should use a single same-origin endpoint/reverse proxy so refresh cookies and Origin/Host protections continue to work.
- For installable PWA/service-worker support on remote LAN clients, configure HTTPS with a certificate trusted by the client devices. Plain HTTP on a LAN IP can be used as a browser-based development/test entry point, but is not equivalent to a secure production PWA origin.

## Consequences

- No per-browser offline sales database, offline unlock workflow, passkey registration, signed grant, or background sale synchronization is needed for normal v1 checkout.
- Catalogue, pricing, stock, users, and sales are consistent across all terminals because the server is authoritative.
- The server is a single point of availability; backup, restore, UPS, and a stable LAN become important operational controls.
