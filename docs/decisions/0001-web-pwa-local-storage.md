# ADR 0001: Web PWA local persistence

- Status: Accepted
- Date: 2026-12-04
- Decision owners: ArttechPOS product/architecture

## Context

ArttechPOS is a hybrid online/offline POS. The selected client runtime is a browser-installed Web PWA. The previous proposal used SQLite per POS device, which assumes a native runtime or a SQLite WebAssembly layer and adds complexity that a standard browser PWA does not need.

## Decision

Use **IndexedDB** as the local structured data store for each PWA installation (browser profile on a device). Use **Dexie** as the initial IndexedDB adapter candidate, behind repository interfaces so the storage implementation remains replaceable.

Use a Service Worker to cache the application shell and static assets so the PWA can launch offline. Do not use the Service Worker Cache API as the transactional business database.

The central Rust API continues to use PostgreSQL through SQLx. The browser-local data model is not required to mirror PostgreSQL tables one-to-one.

## Required behavior

1. A completed offline sale and its outbox event must be committed atomically in one IndexedDB read-write transaction.
2. Generate globally unique UUIDs on the client for local transactions and sync events.
3. Retain local sales until the server acknowledges durable acceptance.
4. Make upload processing idempotent on the server and safe to retry after network interruption.
5. Request persistent browser storage where supported; handle quota errors and storage loss as explicit operational states.
6. Do not assume Background Sync is available. Retry on app launch, connectivity recovery, and while the application is active.
7. Show the cashier clear online/offline and pending-sync status. Do not claim a transaction is centrally synchronized until acknowledged.
8. Keep legally controlled tax-document numbering separate from local offline sale IDs.

## Consequences

### Benefits

- Native browser technology with no SQLite WASM runtime.
- Simpler deployment and fewer runtime compatibility concerns.
- IndexedDB supports structured records, indexes, and transactional writes.
- Service Worker responsibilities remain separate from business-data persistence.

### Trade-offs and risks

- IndexedDB is scoped to the browser origin/profile, not a portable native database file.
- Browser storage can be cleared or quota-limited. Persistent storage is best-effort and is not a backup.
- Data access uses IndexedDB APIs rather than SQL.
- Multi-tab access, schema upgrades, and browser-specific behavior need explicit tests.

## Rejected alternative

SQLite compiled to WebAssembly was not selected for v1. It may be reconsidered if future requirements need SQL compatibility or a portable SQLite database file, after validating browser storage backends and operational support.

## Validation before production

Test offline sale commit, browser close/reopen, interrupted sync, duplicate event delivery, IndexedDB upgrade, storage quota failure, and recovery/backup procedures on supported browsers and target POS devices.
