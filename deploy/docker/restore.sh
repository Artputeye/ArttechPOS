#!/usr/bin/env bash
set -Eeuo pipefail
ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$ROOT_DIR"
ENV_FILE="deploy/docker/production.env"
DUMP_FILE="${1:-}"
if [[ ! -f "$ENV_FILE" || ! -f "$DUMP_FILE" ]]; then
  echo "Usage: bash $0 backups/arttechpos-YYYYMMDDTHHMMSSZ.dump" >&2
  exit 1
fi
set -a
# shellcheck disable=SC1091
source "$ENV_FILE"
set +a
echo "WARNING: this replaces objects in database '$POSTGRES_DB'."
read -r -p "Type RESTORE to continue: " CONFIRM
[[ "$CONFIRM" == "RESTORE" ]] || { echo "Cancelled."; exit 1; }
docker compose --env-file "$ENV_FILE" -f deploy/docker/compose.yaml stop app
docker compose --env-file "$ENV_FILE" -f deploy/docker/compose.yaml exec -T db \
  pg_restore --exit-on-error -U "$POSTGRES_USER" -d "$POSTGRES_DB" --clean --if-exists --no-owner < "$DUMP_FILE"
echo "Restore completed. Run migrations if the restored version requires them, then start the app:"
echo "docker compose --env-file $ENV_FILE -f deploy/docker/compose.yaml up -d app"
