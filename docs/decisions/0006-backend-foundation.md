# ADR 0006: Backend foundation and local development database

- Status: Accepted
- Date: 2026-12-04

## Decision

- Use a Rust Cargo workspace with the API application in `backend/`.
- Use Axum for HTTP routing, Tokio for async runtime, SQLx with PostgreSQL for persistence, and `tracing` for structured application logs.
- Load local configuration from environment variables; `.env` is local-only and `.env.example` documents required values.
- Expose `/health/live` for process liveness and `/health/ready` for PostgreSQL readiness. Readiness must return HTTP 503 when the database cannot be reached.
- Keep SQLx migrations under `backend/migrations/`; the dedicated `backend/src/bin/migrate.rs` runner embeds and applies them using the configured non-superuser `DATABASE_URL`.
- Keep PostgreSQL administration credentials separate from the API and migration runner. Serena may use the configured admin connection for explicitly scoped database administration, but the application must never use a Superuser URL.
- Use Docker Compose to run PostgreSQL locally with a named data volume and loopback-only port binding.

## Consequences

- The backend can start independently of the frontend and report process/database health separately.
- Database credentials must be changed for any shared or production environment; example credentials are development-only.
- Existing schema applied directly with `psql` must be baselined into SQLx's `_sqlx_migrations` ledger before running the embedded migrator against that database.
- Rust toolchain and dependency compilation must be verified on the developer machine before this foundation can be considered build-validated.
