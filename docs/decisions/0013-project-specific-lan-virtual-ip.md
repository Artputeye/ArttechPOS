# ADR 0013: Project-specific LAN Virtual IP and mDNS

Date: 2026-12-14
Status: Accepted

## Context

ArttechPOS is one independent project on a server that may host other projects. Each project needs a dedicated LAN IPv4 address so different projects can reuse the same TCP port. Client devices use multiple operating systems. The current server is Windows Desktop; future hosts may be Raspberry Pi 4 or Pi 5.

## Decision

- Each project receives a dedicated secondary IPv4 address on the host LAN interface.
- Docker publishes the application port bound specifically to HOST_IP. HOST_PORT may be reused by another project when its IP differs.
- The project hostname must end in .local and is resolved through multicast DNS (mDNS); MikroTik Local DNS is not required for initial access.
- On Windows, an administrator-run setup script installs a Python zeroconf responder and registers a startup Scheduled Task running as SYSTEM. It advertises the project's .local host record to its Virtual IP.
- On Raspberry Pi OS/Debian, Avahi publishes the .local host record through /etc/avahi/hosts.
- The application remains OS-independent. Host IP and mDNS setup are deployment responsibilities; the browser never receives administrator or Docker privileges.
- PostgreSQL remains private to the Docker network and is not exposed to LAN clients.

## Operational constraints

- Reserve/exclude the selected address from DHCP and verify it is unused before applying.
- Windows setup requires Python 3 and Internet access for the initial zeroconf dependency installation.
- Raspberry Pi setup requires administrator access and package repository access for Avahi installation.
- mDNS relies on multicast UDP 5353 and is normally scoped to one LAN/VLAN. Networks that isolate multicast require an mDNS reflector/gateway.
- Client OS/browser support varies; validate actual Windows, Android, iOS and Linux client devices. Some Android configurations may not resolve arbitrary .local hostnames consistently.
- MikroTik DNS can be added later as an optional centrally managed alternative; it is not part of the initial mDNS flow.

## Consequences

The same hostname pattern can be used on Windows and Raspberry Pi while preserving project-specific IP/port isolation. Host network changes remain explicit and administrator-approved. The current Windows and Linux scripts configure mDNS but do not change router DNS or DHCP settings.
