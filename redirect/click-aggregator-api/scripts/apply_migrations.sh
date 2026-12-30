#!/bin/bash

# Apply ClickHouse migrations in order: every NNN_*.sql file in ../migrations.
# Statements use IF NOT EXISTS, so running this again changes nothing.
#
# With CLICKHOUSE_REPLICATED=1, every copy of ClickHouse holds all the data.
# The servers need a Keeper and the macros {shard} and {replica}. Run this
# once for each copy: the first run creates the tables, and a new copy then
# gets the tables and their data by itself. It can't be switched on for a
# database that exists.
#
# Credentials go in HTTP headers, never in the URL, so they don't show up in
# process lists, proxies or ClickHouse's own logs.

set -euo pipefail

CLICKHOUSE_HOST="${CLICKHOUSE_HOST:-localhost}"
CLICKHOUSE_PORT="${CLICKHOUSE_PORT:-8123}"
CLICKHOUSE_USER="${CLICKHOUSE_USER:-default}"
CLICKHOUSE_PASSWORD="${CLICKHOUSE_PASSWORD:-clickhouse}"
CLICKHOUSE_DATABASE="${CLICKHOUSE_DATABASE:-shortas}"
CLICKHOUSE_REPLICATED="${CLICKHOUSE_REPLICATED:-0}"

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
    local url="http://${CLICKHOUSE_HOST}:${CLICKHOUSE_PORT}/?database=${database}"
    # Don't wait for a copy that is down. It makes the change when it is back.
    [ "$CLICKHOUSE_REPLICATED" = "1" ] && url="${url}&distributed_ddl_output_mode=none_only_active"
    curl -sS --fail-with-body "$url" \
        -H "X-ClickHouse-User: ${CLICKHOUSE_USER}" \
        -H "X-ClickHouse-Key: ${CLICKHOUSE_PASSWORD}" \
        --data-binary "$query"
}

# Runs a statement of a migration, with replicated tables if asked for.
execute_statement() {
    local statement="$1"
    if [ "$CLICKHOUSE_REPLICATED" = "1" ]; then
        statement=$(sed -E 's/^(\) ENGINE = )([A-Za-z]*MergeTree)/\1Replicated\2/' <<< "$statement")
    fi
    execute_query "$statement" "$CLICKHOUSE_DATABASE"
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
            if ! execute_statement "$current_statement"; then
                echo -e "${RED}✗ Failed to execute statement ${statement_count}${NC}"
                return 1
            fi
            current_statement=""
        fi
    done < "$file"

    if [[ "$current_statement" =~ [^[:space:]] ]]; then
        statement_count=$((statement_count + 1))
        echo "  Executing statement ${statement_count}..."
        if ! execute_statement "$current_statement"; then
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

case "$CLICKHOUSE_REPLICATED" in
    0) engine="" ;;
    1) engine=" ENGINE = Replicated('/clickhouse/databases/${CLICKHOUSE_DATABASE}', '{shard}', '{replica}')" ;;
    *) echo -e "${RED}✗ CLICKHOUSE_REPLICATED must be 0 or 1${NC}"; exit 1 ;;
esac
execute_query "CREATE DATABASE IF NOT EXISTS ${CLICKHOUSE_DATABASE}${engine}"

# In a database of the other kind, tables would be created without a second
# copy and without any error.
actual=$(execute_query "SELECT engine FROM system.databases WHERE name = '${CLICKHOUSE_DATABASE}' FORMAT TSVRaw")
[ "$actual" = "Replicated" ] && is_replicated=1 || is_replicated=0
if [ "$is_replicated" != "$CLICKHOUSE_REPLICATED" ]; then
    echo -e "${RED}✗ The database ${CLICKHOUSE_DATABASE} exists with the engine ${actual}, which doesn't fit CLICKHOUSE_REPLICATED=${CLICKHOUSE_REPLICATED}.${NC}"
    exit 1
fi
if [ "$CLICKHOUSE_REPLICATED" = "1" ]; then
    # A new copy creates the tables in the background.
    execute_query "SYSTEM SYNC DATABASE REPLICA ${CLICKHOUSE_DATABASE}"
fi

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

if [ "$CLICKHOUSE_REPLICATED" = "1" ]; then
    single=$(execute_query "SELECT arrayStringConcat(groupArray(name), ', ') FROM system.tables WHERE database = '${CLICKHOUSE_DATABASE}' AND engine LIKE '%MergeTree' AND engine NOT LIKE 'Replicated%' FORMAT TSVRaw")
    if [ -n "$single" ]; then
        echo -e "${RED}✗ Tables without a second copy: ${single}. Write their engine as ') ENGINE = ...MergeTree' at the start of a line.${NC}"
        exit 1
    fi
fi

echo "========================================"
echo -e "${GREEN}All migrations applied successfully!${NC}"
echo "========================================"
