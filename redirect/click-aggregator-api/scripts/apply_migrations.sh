#!/bin/bash

# Apply ClickHouse migrations in order: every NNN_*.sql file in ../migrations.
# Statements use IF NOT EXISTS, so running this again changes nothing.
#
# Credentials go in HTTP headers, never in the URL, so they don't show up in
# process lists, proxies or ClickHouse's own logs.

set -euo pipefail

CLICKHOUSE_HOST="${CLICKHOUSE_HOST:-localhost}"
CLICKHOUSE_PORT="${CLICKHOUSE_PORT:-8123}"
CLICKHOUSE_USER="${CLICKHOUSE_USER:-default}"
CLICKHOUSE_PASSWORD="${CLICKHOUSE_PASSWORD:-clickhouse}"
CLICKHOUSE_DATABASE="${CLICKHOUSE_DATABASE:-shortas}"

RED='\033[0;31m'
GREEN='\033[0;32m'
BLUE='\033[0;34m'
NC='\033[0m'

SCRIPT_DIR="$( cd "$( dirname "${BASH_SOURCE[0]}" )" && pwd )"
MIGRATION_DIR="${SCRIPT_DIR}/../migrations"

# Runs one statement. Pass a database name as $2 to run it in that database.
# --fail-with-body is required: ClickHouse returns errors as an HTTP error status
# with the message in the body, and without it curl would exit 0 anyway.
execute_query() {
    local query="$1" database="${2:-}"
    local url="http://${CLICKHOUSE_HOST}:${CLICKHOUSE_PORT}/"
    [ -n "$database" ] && url="${url}?database=${database}"
    curl -sS --fail-with-body "$url" \
        -H "X-ClickHouse-User: ${CLICKHOUSE_USER}" \
        -H "X-ClickHouse-Key: ${CLICKHOUSE_PASSWORD}" \
        --data-binary "$query"
}

# Runs each statement of a file; statements end with a line ending in ';'.
execute_file_statements() {
    local file="$1" current_statement="" statement_count=0 line

    while IFS= read -r line || [ -n "$line" ]; do
        # Skip blank and comment-only lines between statements
        if [ -z "$current_statement" ]; then
            if [[ "$line" =~ ^[[:space:]]*$ ]] || [[ "$line" =~ ^[[:space:]]*--.*$ ]]; then
                continue
            fi
        fi
        current_statement="${current_statement}${line}"$'\n'
        if [[ "$line" =~ \;[[:space:]]*$ ]]; then
            statement_count=$((statement_count + 1))
            echo "  Executing statement ${statement_count}..."
            if ! execute_query "$current_statement" "$CLICKHOUSE_DATABASE"; then
                echo -e "${RED}✗ Failed to execute statement ${statement_count}${NC}"
                return 1
            fi
            current_statement=""
        fi
    done < "$file"

    if [[ "$current_statement" =~ [^[:space:]] ]]; then
        statement_count=$((statement_count + 1))
        echo "  Executing statement ${statement_count}..."
        if ! execute_query "$current_statement" "$CLICKHOUSE_DATABASE"; then
            echo -e "${RED}✗ Failed to execute statement ${statement_count}${NC}"
            return 1
        fi
    fi

    echo -e "${GREEN}✓ Executed ${statement_count} statements${NC}"
}

echo "========================================"
echo "Applying ClickHouse Migrations"
echo "========================================"
echo "Host: ${CLICKHOUSE_HOST}:${CLICKHOUSE_PORT}"
echo "Database: ${CLICKHOUSE_DATABASE}"
echo "Time: $(date)"
echo "========================================"
echo ""

execute_query "CREATE DATABASE IF NOT EXISTS ${CLICKHOUSE_DATABASE}"

# IF NOT EXISTS would keep the tables of earlier migrations, and the services
# would then fail against them. They all changed together with the order of
# click_stream, so that tells an old database from a new one.
sorting_key=$(execute_query "SELECT sorting_key FROM system.tables WHERE database = '${CLICKHOUSE_DATABASE}' AND name = 'click_stream' FORMAT TSVRaw")
if [ -n "$sorting_key" ] && [ "$sorting_key" != "workspace_id, created" ]; then
    echo -e "${RED}✗ ${CLICKHOUSE_DATABASE}.click_stream has the old layout (sorted by: ${sorting_key}).${NC}"
    echo "  The ClickHouse schema was replaced. Drop the database and run this again:"
    echo "    CLICKHOUSE_PASSWORD=... bash ${SCRIPT_DIR}/reset_clickhouse.sh"
    exit 1
fi

shopt -s nullglob
migrations=("${MIGRATION_DIR}"/[0-9][0-9][0-9]_*.sql)
if [ ${#migrations[@]} -eq 0 ]; then
    echo -e "${RED}✗ No migrations found in ${MIGRATION_DIR}${NC}"
    exit 1
fi

for file in "${migrations[@]}"; do
    name="$(basename "$file")"
    echo -e "${BLUE}Applying migration ${name}...${NC}"
    if ! execute_file_statements "$file"; then
        echo -e "${RED}✗ Migration ${name} failed${NC}"
        exit 1
    fi
    echo -e "${GREEN}✓ Migration ${name} applied${NC}"
    echo ""
done

echo "========================================"
echo -e "${GREEN}All migrations applied successfully!${NC}"
echo "========================================"
