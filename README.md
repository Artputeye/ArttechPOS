# ArttechPOS

Hybrid Point of Sale platform for a single business and one branch, with a shared stock pool and Thai tax-document/reporting workflows.

## Confirmed architecture

- **Backend:** Rust, Axum, Tokio, SQLx
- **Central database:** PostgreSQL
- **POS local database:** SQLite per device
- **Frontend:** React, TypeScript, Vite, Tailwind CSS
- **Operating mode:** Hybrid online/offline with durable local sales and idempotent synchronization
- **Business scope:** One business, one branch, simple shared inventory
- **Tax scope:** Full tax-document and tax-report workflows
- **Accounting scope:** Tax reporting; General Ledger is not part of v1

## Project documents

- [Project plan](plan.md) — scope, architecture decisions, milestones, acceptance criteria, and progress log.
- [Project structure](struc.md) — repository layout and module ownership.
- [Database schema specification](docs/database/schema.md) — proposed physical schema, constraints, indexes, and relationships.

## Current status

Planning and schema specification. Application source code and database migrations have not yet been created.

## Development prerequisites

The exact runtime and local SQLite implementation will be finalized before implementing the POS local data layer. Never commit credentials, production data, or local database files.

## License

Not yet selected.
