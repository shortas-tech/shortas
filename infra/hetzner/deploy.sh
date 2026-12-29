#!/bin/bash
# Run ON a Hetzner node (data|platform|app) from inside a checkout of this
# repo, after creating infra/hetzner/.env from the matching .env.<role>.example.
# Usage: infra/hetzner/deploy.sh <data|platform|app> [--singleton] [service...]
# With service names, only those are pulled and recreated, e.g.
#   ./deploy.sh app --singleton conversion-attributor
set -euo pipefail

USAGE="Usage: $0 <data|platform|app> [--singleton] [service...]"
ROLE="${1:-}"
shift || true
SINGLETON_FLAG=()
if [[ "${1:-}" == "--singleton" ]]; then
  SINGLETON_FLAG=(--profile singleton)
  shift
fi
SERVICES=("$@")

case "$ROLE" in
  data|platform|app) ;;
  *) echo "$USAGE"; exit 1 ;;
esac

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
cd "$SCRIPT_DIR"

COMPOSE_FILE="docker-compose.${ROLE}.yml"
[[ -f .env ]] || { echo ".env not found — copy .env.${ROLE}.example to .env and fill it in first"; exit 1; }

if [[ "$ROLE" == "app" ]]; then
  # domain-verifier accepts a custom domain only if one of its A records is in
  # this list, and the dashboard shows these IPs as the records to set.
  ALLOWED_IPV4="$(grep -E '^DOMAIN_ALLOWED_IPV4=' .env | cut -d= -f2- | tr -d '"' || true)"
  if [[ -z "$ALLOWED_IPV4" ]]; then
    echo "DOMAIN_ALLOWED_IPV4 is not set in .env — set it to LB \"click\"'s public IP(s), comma-separated"; exit 1
  fi
  if [[ "$ALLOWED_IPV4" == *203.0.113.* ]]; then
    echo "WARNING: DOMAIN_ALLOWED_IPV4 ($ALLOWED_IPV4) still contains the documentation placeholder range 203.0.113.0/24"
  fi
  if ! grep -qE '^DOMAIN_TARGET_NAME="?[^"[:space:]]' .env; then
    echo "WARNING: DOMAIN_TARGET_NAME is not set in .env. Customers will point their domains at the IP itself, and must all change their DNS if it ever changes"
  fi
  docker compose -f "$COMPOSE_FILE" --env-file .env "${SINGLETON_FLAG[@]}" pull "${SERVICES[@]}"
  docker compose -f "$COMPOSE_FILE" --env-file .env "${SINGLETON_FLAG[@]}" up -d "${SERVICES[@]}"
else
  docker compose -f "$COMPOSE_FILE" --env-file .env pull --ignore-pull-failures "${SERVICES[@]}"
  docker compose -f "$COMPOSE_FILE" --env-file .env up -d "${SERVICES[@]}"
fi

docker compose -f "$COMPOSE_FILE" --env-file .env "${SINGLETON_FLAG[@]}" ps
