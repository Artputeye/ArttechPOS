#!/usr/bin/env bash
set -Eeuo pipefail

PROJECT_ID="${2:-arttechpos}"
PROJECT_ROOT="${1:-}"
if [[ $EUID -ne 0 ]]; then
  echo "Usage: sudo $0 [arttechpos-project-folder] [project-id]" >&2
  echo "Example: sudo $0 /opt/ArttechPOS arttechpos" >&2
  exit 1
fi
if [[ -z "$PROJECT_ROOT" ]]; then
  read -r -p "ArttechPOS project folder (contains deploy/docker/compose.yaml): " PROJECT_ROOT
fi
if [[ -z "$PROJECT_ROOT" ]]; then echo "Project folder is required." >&2; exit 2; fi
PROJECT_ROOT="$(realpath "$PROJECT_ROOT")"
ENV_FILE="$PROJECT_ROOT/deploy/docker/production.env"
COMPOSE_FILE="$PROJECT_ROOT/deploy/docker/compose.yaml"
CONFIG_DIR="/etc/arttechpos"
CONFIG_FILE="$CONFIG_DIR/network-agent.json"
AGENT_DIR="/usr/local/lib/arttechpos"
AGENT_FILE="$AGENT_DIR/network-agent-linux.py"
SERVICE_FILE="/etc/systemd/system/arttechpos-network-agent.service"

[[ "$PROJECT_ID" =~ ^[a-z0-9][a-z0-9-]{0,31}$ ]] || { echo "Invalid project ID." >&2; exit 2; }
[[ -f "$ENV_FILE" && -f "$COMPOSE_FILE" ]] || { echo "Project root must contain deploy/docker/compose.yaml and production.env." >&2; exit 1; }
source /etc/os-release
case "${ID:-}" in
  debian|raspbian) [[ "${VERSION_ID%%.*}" -ge 12 ]] || { echo "Debian 12 / Raspberry Pi OS Bookworm or newer is required." >&2; exit 1; } ;;
  ubuntu) [[ "${VERSION_ID%%.*}" -ge 22 ]] || { echo "Ubuntu 22.04 or newer is required." >&2; exit 1; } ;;
  *) echo "Supported systems: Debian 12+, Ubuntu 22.04+, and Raspberry Pi OS Bookworm+." >&2; exit 1 ;;
esac
for command in apt-get systemctl docker python3 nmcli; do
  command -v "$command" >/dev/null || { echo "Required command not found: $command" >&2; exit 1; }
done
systemctl is-active --quiet NetworkManager || {
  echo "NetworkManager is not active. This installer supports Debian, Ubuntu, and Raspberry Pi OS hosts managed by NetworkManager." >&2
  echo "No network settings were changed. Enable NetworkManager or use a supported host before continuing." >&2
  exit 1
}
docker info >/dev/null 2>&1 || { echo "Docker Engine must be running before installation." >&2; exit 1; }
docker compose version >/dev/null 2>&1 || { echo "Docker Compose v2 plugin is required." >&2; exit 1; }
docker compose --env-file "$ENV_FILE" -f "$COMPOSE_FILE" config --quiet || { echo "Docker Compose configuration is invalid; no Agent settings were changed." >&2; exit 1; }
APP_CONTAINER_ID="$(docker compose --env-file "$ENV_FILE" -f "$COMPOSE_FILE" ps -q app)"
[[ -n "$APP_CONTAINER_ID" ]] || { echo "The ArttechPOS app container must already be running before installing the Network Agent." >&2; exit 1; }

SOURCE_AGENT="$(cd "$(dirname "$0")" && pwd)/network-agent-linux.py"
[[ -f "$SOURCE_AGENT" ]] || { echo "network-agent-linux.py is missing beside this installer." >&2; exit 1; }

export DEBIAN_FRONTEND=noninteractive
apt-get update
apt-get install -y avahi-daemon iputils-arping python3 curl

install -d -m 0755 "$AGENT_DIR" "$CONFIG_DIR"
install -m 0755 "$SOURCE_AGENT" "$AGENT_FILE"

TOKEN="$(python3 -c 'import secrets; print(secrets.token_hex(32))')"
export PROJECT_ID PROJECT_ROOT TOKEN CONFIG_FILE
python3 <<'PY'
import json, os, pathlib, subprocess, tempfile
path = pathlib.Path(os.environ["CONFIG_FILE"])
data = {"projects": {}}
if path.exists():
    with path.open(encoding="utf-8") as f: data = json.load(f)
projects = data.setdefault("projects", {})
project_id = os.environ["PROJECT_ID"]
projects[project_id] = {
    "project_root": os.environ["PROJECT_ROOT"],
    "token": os.environ["TOKEN"],
    "allowed_networks": []
}
networks = subprocess.run(["docker", "network", "ls", "-q"], check=True, text=True, capture_output=True).stdout.split()
if networks:
    inspected = subprocess.run(["docker", "network", "inspect", *networks], check=True, text=True, capture_output=True)
    for network in json.loads(inspected.stdout):
        for config in network.get("IPAM", {}).get("Config", []):
            subnet = config.get("Subnet")
            if subnet and ":" not in subnet:
                projects[project_id]["allowed_networks"].append(subnet)
projects[project_id]["allowed_networks"] = sorted(set(projects[project_id]["allowed_networks"]))
if not projects[project_id]["allowed_networks"]:
    raise SystemExit("No Docker IPv4 network subnet was found. Start the ArttechPOS app container and retry.")
path.parent.mkdir(parents=True, exist_ok=True)
fd, temp_name = tempfile.mkstemp(prefix=".network-agent-", dir=str(path.parent))
try:
    with os.fdopen(fd, "w", encoding="utf-8") as f:
        json.dump(data, f, indent=2)
        f.write("\n")
    os.chmod(temp_name, 0o600)
    os.replace(temp_name, path)
finally:
    if os.path.exists(temp_name): os.unlink(temp_name)
PY
chmod 0600 "$CONFIG_FILE"
chown root:root "$CONFIG_FILE"

ENV_BACKUP="$ENV_FILE.network-agent-backup-$(date +%Y%m%d-%H%M%S)"
cp -a "$ENV_FILE" "$ENV_BACKUP"
export ENV_FILE TOKEN
python3 <<'PY'
import os, pathlib, re, tempfile
path = pathlib.Path(os.environ["ENV_FILE"])
original_stat = path.stat()
lines = path.read_text(encoding="utf-8").splitlines()
values = {
    "NETWORK_AGENT_URL": "http://host.docker.internal:8765",
    "NETWORK_AGENT_TOKEN": os.environ["TOKEN"],
}
for key, value in values.items():
    pattern = re.compile(r"^\s*" + re.escape(key) + r"\s*=")
    found = [i for i, line in enumerate(lines) if pattern.match(line)]
    if len(found) > 1: raise SystemExit("production.env contains duplicate " + key + " entries")
    if found: lines[found[0]] = key + "=" + value
    else: lines.append(key + "=" + value)
fd, temp_name = tempfile.mkstemp(prefix=".production-env-", dir=str(path.parent))
try:
    with os.fdopen(fd, "w", encoding="utf-8") as f: f.write("\n".join(lines) + "\n")
    os.chmod(temp_name, 0o600)
    os.chown(temp_name, original_stat.st_uid, original_stat.st_gid)
    os.replace(temp_name, path)
finally:
    if os.path.exists(temp_name): os.unlink(temp_name)
PY
chmod 0600 "$ENV_FILE"

if command -v ufw >/dev/null && ufw status 2>/dev/null | grep -q "Status: active"; then
  while IFS= read -r subnet; do
    [[ -n "$subnet" ]] || continue
    ufw allow from "$subnet" to any port 8765 proto tcp comment "ArttechPOS-Network-Agent" >/dev/null
  done < <(python3 -c 'import json,sys; d=json.load(open(sys.argv[1])); print("\n".join(d["projects"][sys.argv[2]].get("allowed_networks", [])))' "$CONFIG_FILE" "$PROJECT_ID")
fi

PROJECT_ROOT_SYSTEMD="$(systemd-escape --path -- "$PROJECT_ROOT")"
READ_WRITE_PATHS="/var/log /etc/avahi /etc/NetworkManager /etc/arttechpos $PROJECT_ROOT_SYSTEMD"
if [[ -d /etc/ufw ]]; then READ_WRITE_PATHS+=" /etc/ufw"; fi
cat > "$SERVICE_FILE" <<UNIT
[Unit]
Description=ArttechPOS Network Agent
After=network-online.target docker.service
Wants=network-online.target
Requires=docker.service

[Service]
Type=simple
User=root
Group=root
Environment=NETWORK_AGENT_BIND=0.0.0.0
ExecStart=/usr/bin/python3 /usr/local/lib/arttechpos/network-agent-linux.py
Restart=always
RestartSec=3
NoNewPrivileges=true
PrivateTmp=true
ProtectSystem=full
ReadWritePaths=$READ_WRITE_PATHS

[Install]
WantedBy=multi-user.target
UNIT
chmod 0644 "$SERVICE_FILE"

systemctl enable --now avahi-daemon
systemctl daemon-reload
systemctl enable --now arttechpos-network-agent.service

pushd "$PROJECT_ROOT/deploy/docker" >/dev/null
docker compose --env-file production.env -f compose.yaml config --quiet
docker compose --env-file production.env -f compose.yaml up -d --no-deps app
popd >/dev/null

for attempt in {1..15}; do
  if curl --fail --silent --max-time 2 http://127.0.0.1:8765/health >/dev/null; then
    echo "ArttechPOS Linux Network Agent installed and healthy."
    echo "Project: $PROJECT_ID"
    echo "Service: systemctl status arttechpos-network-agent"
    echo "Agent log: /var/log/arttechpos-network-agent.log"
    echo "Production environment backup: $ENV_BACKUP"
    echo "mDNS: systemctl status avahi-daemon"
    echo "Open Settings > Network in ArttechPOS to configure the Virtual IP."
    exit 0
  fi
  sleep 1
done

echo "Network Agent did not become healthy. Inspect: journalctl -u arttechpos-network-agent -n 100" >&2
exit 1
