# ADR 0002: Manager-only negative-stock override

- Status: Accepted
- Date: 2026-12-04
- Decision owners: ArttechPOS product/architecture

## Context

ArttechPOS has one shared stock pool, but multiple PWA devices may sell against cached stock while online or offline. The business requires a controlled exception path without allowing ordinary cashier accounts to oversell.

## Decision

Negative stock is blocked by default. Only a user granted the RBAC permission `inventory.negative_stock.override` may approve an exception. The built-in Manager role receives this permission by default; Cashier does not.

The backend is authoritative. Hiding or disabling a frontend control is not authorization. The backend checks the permission for every affected sale line, rechecks central stock under row lock, and persists the approval, sale, stock movement, balance update, audit event, and any offline-grant consumption atomically.

Each affected line requires a reason and an immutable approval record containing cashier, approver, device, product, quantity before sale, sold quantity, shortage, approval mode, and timestamps.

## Offline behavior

A normal cached role label or stale permission list is not sufficient to approve negative stock offline.

An offline exception is accepted only when the PWA has a valid server-signed, device-bound, short-lived Manager grant issued before disconnection. The grant is bound to the Manager identity, device, permission, expiry, and unique grant ID. The server validates and consumes it atomically when the sale syncs. If the grant is missing, expired, revoked, invalid, or already consumed, the negative-stock exception is rejected and must be resolved by an authorized online Manager.

## Consequences

- Cashier checkout cannot knowingly create negative stock.
- Manager exceptions remain attributable and reviewable.
- Central stock is rechecked at acceptance, so stale offline stock snapshots do not silently bypass the policy.
- Offline override requires careful grant lifecycle, signature verification, device revocation, and conflict handling.
- If offline grant infrastructure is not implemented and tested, offline negative-stock overrides remain disabled.

## Acceptance tests

1. Cashier attempts to sell more than cached stock: blocked locally.
2. Manager without the override permission: blocked.
3. Manager with permission sells beyond stock online: accepted with reason and approval audit.
4. A regular sale with sufficient stock: no override approval record required.
5. Duplicate sync delivery: no duplicate sale, movement, approval, or grant consumption.
6. Offline sale with valid device-bound Manager grant: accepted once after server validation.
7. Offline sale with missing/expired/revoked/wrong-device/already-consumed grant: override rejected.
8. Two devices sell the same remaining stock: central row-lock/recheck determines the accepted quantity; any additional negative quantity requires a valid Manager approval.
9. A permission change or grant revocation is enforced by the server for subsequent online actions and sync processing.
