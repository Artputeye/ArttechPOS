#!/usr/bin/env bash
set -Eeuo pipefail

if [[ $EUID -ne 0 ]]; then echo "Run this script as root." >&2; exit 1; fi
if [[ $# -ne 4 ]]; then echo "Usage: $0 <virtual-ip> <hostname.local> <port> <project-id>" >&2; exit 2; fi

IP="$1"; HOST="$2"; PORT="$3"; PROJECT_ID="$4"
PROJECT_ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
ENV_FILE="$PROJECT_ROOT/deploy/docker/production.env"
COMPOSE_FILE="$PROJECT_ROOT/deploy/docker/compose.yaml"
AVAHI_HOSTS="/etc/avahi/hosts"
BACKUP_SUFFIX="$(date +%Y%m%d-%H%M%S)"
ENV_BACKUP=""
AVAHI_BACKUP=""
ADDRESS_ADDED=0
CONNECTION_ADDRESS_ADDED=0
UFW_RULE_ADDED=0
LAN_CIDR=""
CONNECTION=""
INTERFACE=""
PREFIX=""

python3 - "$IP" "$HOST" "$PORT" "$PROJECT_ID" <<'PY'
import ipaddress, re, sys
ipaddress.IPv4Address(sys.argv[1])
host = sys.argv[2].lower()
if not host.endswith(".local") or any(not re.fullmatch(r"[a-z0-9](?:[a-z0-9-]*[a-z0-9])?", p) for p in host.split(".")):
    raise SystemExit("Hostname must be a valid .local name")
if not 1 <= int(sys.argv[3]) <= 65535: raise SystemExit("Invalid TCP port")
if not re.fullmatch(r"[a-z0-9][a-z0-9-]{0,31}", sys.argv[4]): raise SystemExit("Invalid project ID")
PY

[[ -f "$ENV_FILE" && -f "$COMPOSE_FILE" ]] || { echo "ArttechPOS Docker Compose files were not found." >&2; exit 1; }
command -v nmcli >/dev/null || { echo "NetworkManager (nmcli) is required on this Linux host." >&2; exit 1; }
command -v docker >/dev/null || { echo "Docker CLI is required." >&2; exit 1; }
systemctl is-active --quiet NetworkManager || { echo "NetworkManager must be active. No network changes were made." >&2; exit 1; }

ROUTE="$(ip -4 route get 1.1.1.1 2>/dev/null | head -n1)"
INTERFACE="$(awk '{for(i=1;i<=NF;i++) if($i=="dev"){print $(i+1); exit}}' <<<"$ROUTE")"
[[ -n "$INTERFACE" ]] || { echo "Could not identify the active LAN interface." >&2; exit 1; }
PRIMARY="$(ip -o -4 addr show dev "$INTERFACE" scope global | awk 'NR==1{print $4}')"
[[ -n "$PRIMARY" ]] || { echo "No active IPv4 address found on $INTERFACE." >&2; exit 1; }
PREFIX="${PRIMARY#*/}"
LAN_CIDR="$(python3 -c 'import ipaddress,sys; print(ipaddress.ip_interface(sys.argv[1]).network)' "$PRIMARY")"
python3 - "$IP" "$PRIMARY" <<'PY'
import ipaddress, sys
target=ipaddress.IPv4Address(sys.argv[1])
network=ipaddress.ip_interface(sys.argv[2]).network
if target not in network or target in (network.network_address, network.broadcast_address):
    raise SystemExit("Requested Virtual IP must be an unused host address in the active LAN subnet " + str(network))
PY

if ip -o -4 addr show | awk '{print $4}' | cut -d/ -f1 | grep -Fxq "$IP"; then
  echo "IP $IP is already assigned on this host. Choose another address." >&2; exit 1
fi
if command -v arping >/dev/null; then
  if arping -D -I "$INTERFACE" -c 2 -w 3 "$IP" >/dev/null 2>&1; then :; else
    echo "The requested IP appears to be in use (ARP duplicate check). Choose another address." >&2; exit 1
  fi
fi

CONNECTION="$(nmcli -g GENERAL.CONNECTION device show "$INTERFACE" | head -n1)"
[[ -n "$CONNECTION" && "$CONNECTION" != "--" ]] || { echo "No active NetworkManager connection found for $INTERFACE." >&2; exit 1; }
if ! nmcli -g ipv4.addresses connection show "$CONNECTION" | tr ',' '\n' | grep -Fq "$IP/"; then
  nmcli connection modify "$CONNECTION" +ipv4.addresses "$IP/$PREFIX"
  CONNECTION_ADDRESS_ADDED=1
fi

ENV_BACKUP="$ENV_FILE.backup-$BACKUP_SUFFIX"
cp -a "$ENV_FILE" "$ENV_BACKUP"
AVAHI_BACKUP="$AVAHI_HOSTS.backup-$BACKUP_SUFFIX"
if [[ -f "$AVAHI_HOSTS" ]]; then cp -a "$AVAHI_HOSTS" "$AVAHI_BACKUP"; else : > "$AVAHI_BACKUP"; fi

rollback() {
  local rc=$?
  if [[ $rc -ne 0 ]]; then
    echo "Deployment failed; restoring Docker environment and mDNS host records." >&2
    [[ -n "$ENV_BACKUP" && -f "$ENV_BACKUP" ]] && cp -a "$ENV_BACKUP" "$ENV_FILE"
    [[ -n "$AVAHI_BACKUP" && -f "$AVAHI_BACKUP" ]] && cp -a "$AVAHI_BACKUP" "$AVAHI_HOSTS"
    if [[ $ADDRESS_ADDED -eq 1 ]]; then ip address del "$IP/$PREFIX" dev "$INTERFACE" 2>/dev/null || true; fi
    if [[ "$CONNECTION_ADDRESS_ADDED" -eq 1 && -n "$CONNECTION" ]]; then nmcli connection modify "$CONNECTION" -ipv4.addresses "$IP/$PREFIX" >/dev/null 2>&1 || true; fi
    if [[ "$UFW_RULE_ADDED" -eq 1 ]] && command -v ufw >/dev/null; then ufw --force delete allow from "$LAN_CIDR" to "$IP" port "$PORT" proto tcp >/dev/null 2>&1 || true; fi
    systemctl restart avahi-daemon >/dev/null 2>&1 || true
  fi
  exit "$rc"
}
trap rollback EXIT

if command -v ufw >/dev/null && ufw status 2>/dev/null | grep -q "Status: active"; then
  UFW_OUTPUT="$(ufw allow from "$LAN_CIDR" to "$IP" port "$PORT" proto tcp comment "ArttechPOS-$PROJECT_ID" 2>&1)"
  if [[ "$UFW_OUTPUT" != *"Skipping adding existing rule"* ]]; then UFW_RULE_ADDED=1; fi
fi

if ! ip -o -4 addr show dev "$INTERFACE" | awk '{print $4}' | cut -d/ -f1 | grep -Fxq "$IP"; then
  ip address add "$IP/$PREFIX" dev "$INTERFACE"
  ADDRESS_ADDED=1
fi

TMP_ENV="$(mktemp "${ENV_FILE}.XXXXXX")"
python3 - "$ENV_FILE" "$TMP_ENV" "$IP" "$PORT" <<'PY'
import os, re, sys
source, target, ip, port = sys.argv[1:]
with open(source, encoding="utf-8") as f: lines=f.read().splitlines()
for key, value in (("HOST_IP", ip), ("HOST_PORT", port)):
    pattern=re.compile(r"^\s*"+re.escape(key)+r"\s*=")
    found=[i for i,line in enumerate(lines) if pattern.match(line)]
    if len(found)>1: raise SystemExit("production.env contains duplicate "+key+" entries")
    if found: lines[found[0]]=key+"="+value
    else: lines.append(key+"="+value)
with open(target, "w", encoding="utf-8", newline="\n") as f: f.write("\n".join(lines)+"\n")
os.chmod(target, os.stat(source).st_mode & 0o777)
PY
mv "$TMP_ENV" "$ENV_FILE"

install -d -m 0755 /etc/avahi
touch "$AVAHI_HOSTS"
TMP_HOSTS="$(mktemp /etc/avahi/hosts.XXXXXX)"
awk -v host="$HOST" 'NF < 2 || $2 != host { print }' "$AVAHI_HOSTS" > "$TMP_HOSTS"
printf '%s %s\n' "$IP" "$HOST" >> "$TMP_HOSTS"
install -m 0644 "$TMP_HOSTS" "$AVAHI_HOSTS"
rm -f "$TMP_HOSTS"
systemctl enable --now avahi-daemon
systemctl restart avahi-daemon

nmcli device reapply "$INTERFACE" >/dev/null 2>&1 || true
if ! ip -o -4 addr show dev "$INTERFACE" | awk '{print $4}' | cut -d/ -f1 | grep -Fxq "$IP"; then
  ip address add "$IP/$PREFIX" dev "$INTERFACE"
  ADDRESS_ADDED=1
fi

docker compose --env-file "$ENV_FILE" -f "$COMPOSE_FILE" config --quiet
RESTART_UNIT="arttechpos-app-restart-$PROJECT_ID"
systemd-run --quiet --unit="$RESTART_UNIT" --on-active=12s --timer-property=AccuracySec=1s \
  --working-directory="$PROJECT_ROOT/deploy/docker" \
  /usr/bin/docker compose --env-file production.env -f compose.yaml up -d --no-deps app

trap - EXIT
echo "ArttechPOS Virtual IP: $IP/$PREFIX on $INTERFACE"
echo "ArttechPOS URL: http://$IP:$PORT"
echo "mDNS hostname: http://$HOST"
echo "Docker app restart queued; the current browser connection may briefly disconnect."
echo "Backup: $ENV_BACKUP"
