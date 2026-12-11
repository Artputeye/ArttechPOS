# ADR 0013: Dual-screen customer display with a future LAN transport seam

- Date: 2026-12-11
- Status: Accepted

## Context

The store currently uses one POS computer with a second physical customer-facing monitor. Sending checkout updates through the application server would add unnecessary server work and operational complexity for this setup. The store may later want a customer-facing tablet or display on a separate LAN device.

## Decision

1. Use a separate `/customer-display` browser window on the same POS computer as the default deployment.
2. Keep local real-time updates on the browser's `BroadcastChannel`; do not route dual-screen cart updates through the API or PostgreSQL.
3. Keep the customer display presentation independent from its transport through the `CustomerDisplayTransport` interface.
4. The current `createLocalCustomerDisplayTransport` adapter implements that interface with `BroadcastChannel`.
5. A future LAN adapter may implement the same interface using an authenticated server relay (for example WebSocket). It must be opt-in and must not change the customer-display presentation or add background server traffic to the current local mode.
6. Promotion content is presented in dedicated customer-display regions, separate from the live cart and amount due. Campaign management and remote media delivery are future work.

## Consequences

- Current dual-screen mode requires no new backend endpoint, database table, or server relay.
- Both windows must run in the same browser profile on the same computer for the local channel to work.
- A separate LAN display will require a separately approved authenticated relay, pairing/access controls, and multi-client tests.
- Promotion regions are visual slots; this ADR does not imply a promotion-management module exists.
