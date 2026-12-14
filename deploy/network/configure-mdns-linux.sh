#!/usr/bin/env bash
set -euo pipefail
if [[ $# -ne 2 ]]; then echo "Usage: sudo $0 <virtual-ip> <hostname.local>" >&2; exit 2; fi
IP="$1"; HOST="$2"
if [[ "$HOST" != *.local || "$HOST" == .* || "$HOST" == *..* ]]; then echo "Hostname must end in .local" >&2; exit 2; fi
python3 - "$IP" <<'PY'
import ipaddress, sys
ipaddress.IPv4Address(sys.argv[1])
PY
if ! command -v avahi-daemon >/dev/null 2>&1; then
  apt-get update
  DEBIAN_FRONTEND=noninteractive apt-get install -y avahi-daemon
fi
install -d -m 0755 /etc/avahi
touch /etc/avahi/hosts
tmp="$(mktemp)"
grep -vF " $HOST" /etc/avahi/hosts > "$tmp" || true
printf "%s %s\n" "$IP" "$HOST" >> "$tmp"
install -m 0644 "$tmp" /etc/avahi/hosts
rm -f "$tmp"
systemctl enable --now avahi-daemon
systemctl restart avahi-daemon
echo "mDNS configured: http://$HOST"
