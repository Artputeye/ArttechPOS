# ArttechPOS Linux Network Agent

## Supported host

Debian 12+, Ubuntu 22.04+, or Raspberry Pi OS Bookworm or newer, with NetworkManager managing the active LAN interface. Docker Engine + Compose v2 and systemd must already be installed and running. The installer refuses to modify a host whose active network is not managed by NetworkManager.

## Install

From the ArttechPOS project folder:

\`\`\`bash
sudo bash ./deploy/network/install-network-agent-linux.sh /opt/ArttechPOS arttechpos
\`\`\`

Replace /opt/ArttechPOS with the actual project directory. The installer:

- Installs Avahi, Python 3, curl, and ARP duplicate-address detection.
- Installs the standard-library Python Network Agent and registers arttechpos-network-agent.service with systemd.
- Creates a random per-project bearer token and stores the root-only project registry in /etc/arttechpos/network-agent.json.
- Restricts deployment requests to source addresses belonging to Docker networks registered at installation time, in addition to requiring the project token.
- Updates only NETWORK_AGENT_URL and NETWORK_AGENT_TOKEN in deploy/docker/production.env, preserving other settings; backs up the previous file, preserves its owner, and restricts it to owner-only access (0600).
- Validates Docker Compose and recreates only the ArttechPOS app container so it can load the token.
- Enables Avahi for .local mDNS announcements.

After installation, open **Settings → Network** and deploy an unused LAN IPv4 address, a .local hostname, and the desired host port. The Linux deployment script uses NetworkManager to persist the additional IPv4 address without taking the primary interface down. It updates the Avahi host record and schedules only the app container restart after the API response can return.

## Service checks

\`\`\`bash
sudo systemctl status arttechpos-network-agent
sudo systemctl status avahi-daemon
curl http://127.0.0.1:8765/health
sudo journalctl -u arttechpos-network-agent -n 100
\`\`\`

## Security and limitations

- The Agent listens on TCP 8765 and requires a random 256-bit bearer token. It also checks that deployment requests originate from a Docker network recorded by the installer. UFW, when active, is opened only for those Docker subnets.
- Project tokens are stored in the app's private production.env and in a root-only host registry. Do not publish TCP 8765 to the Internet.
- The backend independently requires an authenticated Manager account.
- The host Agent runs as root because applying a Virtual IP and changing Docker host binding require administrative privileges.
- Reserve the Virtual IP outside the DHCP pool and verify it is unused before deployment.
- mDNS uses multicast UDP 5353 and is normally limited to the local VLAN. Client support for arbitrary .local hostnames varies, particularly across Android devices and browsers.
- MikroTik Local DNS remains optional; it is not required for same-VLAN mDNS.

This installer is for a host where ArttechPOS is already deployed. It does not install the POS application, initialize the database, or remove database volumes.
