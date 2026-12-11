# ArttechPOS

Local-server Point of Sale platform for a single business and one branch, with multiple browser clients over LAN, a shared stock pool, and Thai tax-document/reporting workflows.

## Confirmed architecture

- **Backend:** Rust, Axum, Tokio, SQLx
- **Central database:** PostgreSQL
- **Frontend:** React, TypeScript, Vite, Tailwind CSS
- **Operating mode:** Centralized local-server POS; multiple browser clients connect over the store LAN
- **Business scope:** One business, one branch, simple shared inventory
- **Tax scope:** Full tax-document and tax-report workflows
- **Accounting scope:** Tax reporting; General Ledger is not part of v1

## Project documents

- [Project plan](plan.md) ΓÇö scope, architecture decisions, milestones, acceptance criteria, and progress log.
- [Project structure](struc.md) ΓÇö repository layout and module ownership.
- [Database schema specification](docs/database/schema.md) ΓÇö proposed physical schema, constraints, indexes, and relationships.

## Current status

Foundation implemented: React PWA shell, Rust Axum API scaffold, PostgreSQL migrations, and initial Authentication/RBAC API. See plan.md for remaining work.

## LAN development access

The API binds to `0.0.0.0` by default, and the Vite development server listens on `0.0.0.0:5173`. Start the backend and frontend on the server computer, then open `http://<server-LAN-IP>:5173` from another device on the same LAN. Vite proxies `/api` and `/health` to the backend on port `8080`, so browser requests remain same-origin and the existing cookie/session flow continues to work.

Keep PostgreSQL bound to localhost; LAN clients must access data through the backend API, never directly through the database port. For production, serve the built frontend and API through one same-origin web endpoint/reverse proxy. Use a reserved LAN IP for the server and allow only the required application port through the server firewall.

Never commit credentials, production data, or local database files.

## License

Not yet selected.

## Backend and authentication foundation

- Rust Axum/Tokio/SQLx API; PostgreSQL central database.
- React 19 + TypeScript + Vite + Tailwind CSS PWA frontend.
- SQLx migrations and PostgreSQL schema are under backend/migrations.
- API health routes: GET /health/live and GET /health/ready.
- Authentication routes: POST /api/v1/auth/login, POST /api/v1/auth/refresh, POST /api/v1/auth/logout, GET /api/v1/auth/me.
- Set AUTH_JWT_SECRET (at least 32 bytes) in the ignored local .env file. Defaults are a 15-minute access token and 30-day refresh token.

To create the first Manager account on a newly migrated database, set BOOTSTRAP_MANAGER_USERNAME, BOOTSTRAP_MANAGER_EMAIL (optional), BOOTSTRAP_MANAGER_DISPLAY_NAME, and BOOTSTRAP_MANAGER_PASSWORD in the process environment, then run:

```powershell
cargo run --manifest-path backend/Cargo.toml --bin bootstrap_manager
```

The bootstrap command refuses to run once any user exists. Remove bootstrap variables after use. Do not commit or share bootstrap credentials.

## Docker Compose deployment (local validation / Linux production)

The production stack is under deploy/docker/:
- app: one image containing the Rust API and built React frontend, served from the same origin.
- db: PostgreSQL 18 with a named persistent volume. The database has no published host/LAN port.
- migrate: a one-shot SQLx migration command; run it explicitly before starting or upgrading the app.

### First run (Windows Docker Desktop or Linux)

1. Install Docker Engine + Compose on Linux, or Docker Desktop with Linux containers on Windows.
2. Copy deploy/docker/production.env.example to deploy/docker/production.env. Generate a 64-character hexadecimal POSTGRES_PASSWORD (for example: python -c "import secrets; print(secrets.token_hex(32))") and use the same value in DATABASE_URL. Generate AUTH_JWT_SECRET (for example: python -c "import secrets; print(secrets.token_urlsafe(48))"). Keep the file private; it is ignored by Git and excluded from the Docker build context.
3. Build and start PostgreSQL:

    docker compose --env-file deploy/docker/production.env -f deploy/docker/compose.yaml build
    docker compose --env-file deploy/docker/production.env -f deploy/docker/compose.yaml up -d db

4. Apply migrations, then start the application:

    docker compose --env-file deploy/docker/production.env -f deploy/docker/compose.yaml run --rm migrate
    docker compose --env-file deploy/docker/production.env -f deploy/docker/compose.yaml up -d app

5. Open http://<server-LAN-IP>:8080 from a device on the same LAN. Allow TCP 8080 from the store LAN in the server firewall. Do not publish PostgreSQL port 5432. This HTTP setup is for local/LAN validation; set AUTH_COOKIE_SECURE=true only after serving the app over HTTPS.

To create the first Manager account after migrations, temporarily add BOOTSTRAP_MANAGER_USERNAME, BOOTSTRAP_MANAGER_DISPLAY_NAME, BOOTSTRAP_MANAGER_PASSWORD (at least 8 characters), and optional BOOTSTRAP_MANAGER_EMAIL to production.env, then run:

    docker compose --env-file deploy/docker/production.env -f deploy/docker/compose.yaml run --rm --no-deps --entrypoint /app/bin/bootstrap_manager app

Remove the bootstrap variables immediately afterward. The command refuses to run if any user already exists.

### Updates, backup, and restore

Rebuild the image after code changes, run the migration service, then recreate the app:

    docker compose --env-file deploy/docker/production.env -f deploy/docker/compose.yaml build
    docker compose --env-file deploy/docker/production.env -f deploy/docker/compose.yaml run --rm migrate
    docker compose --env-file deploy/docker/production.env -f deploy/docker/compose.yaml up -d app

On Linux, run bash deploy/docker/backup.sh to create a compressed PostgreSQL dump under the ignored backups/ directory. Run bash deploy/docker/restore.sh backups/<dump-file> to restore; it requires typing RESTORE and stops the app before restoring. Store backup copies separately from the server and test restores periodically. Never delete the named postgres_data volume when updating the app.

The same Linux-container image can be run by Docker Desktop on Windows for local validation. Production target is Linux; domain, public Internet exposure, TLS termination, and remote deployment are intentionally deferred until local development and LAN testing are complete.

## Authentication

All POS clients use the normal Username/Password login and the existing server-managed session. No passkey, WebAuthn, device enrollment, or offline grant is required for normal LAN checkout. See [ADR 0012](docs/decisions/0012-local-server-lan-pos.md) for the accepted operating model.
