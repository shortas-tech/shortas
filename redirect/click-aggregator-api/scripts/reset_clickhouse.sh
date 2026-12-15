#!/bin/bash

# Reset ClickHouse: drop the whole analytics database and create it empty.
# Every click, stat and conversion in it is lost. Run apply_migrations.sh
# afterwards to create the tables again.
#
#   CLICKHOUSE_PASSWORD=... bash reset_clickhouse.sh         # asks first
#   CLICKHOUSE_PASSWORD=... bash reset_clickhouse.sh --yes   # no question
#
# Credentials go in HTTP headers, never in the URL.

set -euo pipefail

CLICKHOUSE_HOST="${CLICKHOUSE_HOST:-localhost}"
CLICKHOUSE_PORT="${CLICKHOUSE_PORT:-8123}"
CLICKHOUSE_USER="${CLICKHOUSE_USER:-default}"
CLICKHOUSE_PASSWORD="${CLICKHOUSE_PASSWORD:-}"
CLICKHOUSE_DATABASE="${CLICKHOUSE_DATABASE:-shortas}"

RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
NC='\033[0m'

execute_query() {
    curl -sSf "http://${CLICKHOUSE_HOST}:${CLICKHOUSE_PORT}/" \
        -H "X-ClickHouse-User: ${CLICKHOUSE_USER}" \
        -H "X-ClickHouse-Key: ${CLICKHOUSE_PASSWORD}" \
        --data-binary "$1"
}

if ! [[ "$CLICKHOUSE_DATABASE" =~ ^[A-Za-z_][A-Za-z0-9_]*$ ]]; then
    echo -e "${RED}✗ Not a database name: ${CLICKHOUSE_DATABASE}${NC}"
    exit 1
fi

echo "========================================"
echo "ClickHouse Reset"
echo "========================================"
echo "Host: ${CLICKHOUSE_HOST}:${CLICKHOUSE_PORT}"
echo "Database: ${CLICKHOUSE_DATABASE}"
echo "========================================"

tables=$(execute_query "SELECT count() FROM system.tables WHERE database = '${CLICKHOUSE_DATABASE}' FORMAT TSVRaw")
echo "Tables and views in ${CLICKHOUSE_DATABASE}: ${tables}"
echo ""

if [ "${1:-}" != "--yes" ]; then
    echo -e "${YELLOW}WARNING: this drops ${CLICKHOUSE_DATABASE} and everything in it.${NC}"
    read -r -p "Type the database name to continue: " confirm
    if [ "$confirm" != "$CLICKHOUSE_DATABASE" ]; then
        echo "Reset cancelled"
        exit 0
    fi
fi

# SYNC waits until the tables' data is gone, so the database can be created
# again straight away.
execute_query "DROP DATABASE IF EXISTS ${CLICKHOUSE_DATABASE} SYNC"
execute_query "CREATE DATABASE ${CLICKHOUSE_DATABASE}"

echo -e "${GREEN}✓ ${CLICKHOUSE_DATABASE} dropped and created empty${NC}"
echo ""
echo "Next: bash $(dirname "$0")/apply_migrations.sh"
