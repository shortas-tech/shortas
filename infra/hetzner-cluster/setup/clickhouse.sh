#!/usr/bin/env bash
# Creates or updates the tables on each copy of ClickHouse. Needs COPIES and
# CLICKHOUSE_PASSWORD. Running it again changes nothing.
set -euo pipefail

for ((copy = 0; copy < COPIES; copy++)); do
  # The cluster refuses the first connections of a new container for a moment,
  # until it has applied the rules for who may connect.
  curl -sS --fail --output /dev/null --retry 30 --retry-delay 1 --retry-all-errors \
    "http://clickhouse-$copy.clickhouse-copies:8123/ping"
  CLICKHOUSE_REPLICATED=1 CLICKHOUSE_HOST="clickhouse-$copy.clickhouse-copies" \
    bash /app/scripts/apply_migrations.sh
done
