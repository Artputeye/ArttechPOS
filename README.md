# ArttechPOS

Hybrid Point of Sale platform for a single business and one branch, with a shared stock pool and Thai tax-document/reporting workflows.

## Confirmed architecture

- **Backend:** Rust, Axum, Tokio, SQLx
- **Central database:** PostgreSQL
- **POS local database:** IndexedDB per browser/device
- **Frontend:** React, TypeScript, Vite, Tailwind CSS
- **Operating mode:** Hybrid online/offline with durable local sales and idempotent synchronization
- **Business scope:** One business, one branch, simple shared inventory
- **Tax scope:** Full tax-document and tax-report workflows
- **Accounting scope:** Tax reporting; General Ledger is not part of v1

## Project documents

- [Project plan](plan.md) ΓÇö scope, architecture decisions, milestones, acceptance criteria, and progress log.
- [Project structure](struc.md) ΓÇö repository layout and module ownership.
- [Database schema specification](docs/database/schema.md) ΓÇö proposed physical schema, constraints, indexes, and relationships.

## Current status

Foundation implemented: React PWA shell, Rust Axum API scaffold, PostgreSQL migrations, and initial Authentication/RBAC API. See plan.md for remaining work.

## Development prerequisites

The exact runtime and local SQLite implementation will be finalized before implementing the POS local data layer. Never commit credentials, production data, or local database files.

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

## WebAuthn passkey configuration

Passkey enrollment requires WEBAUTHN_RP_ID and WEBAUTHN_RP_ORIGIN together. Local development uses localhost and http://localhost:5173. Production must set the exact HTTPS browser origin and its valid relying-party domain. Passkey enrollment is only a foundation: offline cashier reauthentication and offline checkout remain disabled until local assertion verification and signed offline grants are implemented.
