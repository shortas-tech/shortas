#!/bin/bash

# Restore a backup made by backup_clickhouse.sh into a database of its own,
# then compare its row counts with the live database.
#
#   restore_clickhouse.sh                      # newest backup into shortas_restore_check
#   restore_clickhouse.sh 20261213/incr-...    # that backup
#   RESTORE_DATABASE=shortas_old restore_clickhouse.sh ...
#   RESTORE_EXPECT_EQUAL=1 ...                 # fail unless every count matches
#
# The target database must not exist yet; drop an earlier check first:
#   DROP DATABASE shortas_restore_check SYNC
#
# Counts normally differ a little: the live database keeps receiving clicks,
# and merges and TTLs drop rows after the backup. The check fails when a table
# that has rows live is empty in the backup, or (with RESTORE_EXPECT_EQUAL=1)
# when any count differs.
#
# To replace a lost database instead, set RESTORE_DATABASE=shortas on an
# empty server. Restored parts all land on the local hot volume first; TTL
# moves send old data back to the cold volume afterwards.

set -euo pipefail

CLICKHOUSE_HOST="${CLICKHOUSE_HOST:-localhost}"
CLICKHOUSE_PORT="${CLICKHOUSE_PORT:-8123}"
CLICKHOUSE_USER="${CLICKHOUSE_USER:-default}"
CLICKHOUSE_PASSWORD="${CLICKHOUSE_PASSWORD:-}"
CLICKHOUSE_DATABASE="${CLICKHOUSE_DATABASE:-shortas}"
RESTORE_DATABASE="${RESTORE_DATABASE:-${CLICKHOUSE_DATABASE}_restore_check}"
RESTORE_EXPECT_EQUAL="${RESTORE_EXPECT_EQUAL:-0}"

: "${CH_BACKUP_ENDPOINT:?}"
: "${CH_BACKUP_BUCKET:?}"
: "${CH_BACKUP_ACCESS_KEY:?}"
: "${CH_BACKUP_SECRET_KEY:?}"
CH_BACKUP_PREFIX="${CH_BACKUP_PREFIX:-clickhouse}"
CH_BACKUP_REGION="${CH_BACKUP_REGION:-us-east-1}"

log() { echo "$(date -u +%Y-%m-%dT%H:%M:%SZ) $*"; }
trap 'log "Restore failed at line ${LINENO}"' ERR

query() {
    curl -sSf "http://${CLICKHOUSE_HOST}:${CLICKHOUSE_PORT}/" \
        -H "X-ClickHouse-User: ${CLICKHOUSE_USER}" \
        -H "X-ClickHouse-Key: ${CLICKHOUSE_PASSWORD}" \
        --data-binary "$1"
}

s3() {
    AWS_ACCESS_KEY_ID="$CH_BACKUP_ACCESS_KEY" AWS_SECRET_ACCESS_KEY="$CH_BACKUP_SECRET_KEY" \
        AWS_DEFAULT_REGION="$CH_BACKUP_REGION" aws --endpoint-url "$CH_BACKUP_ENDPOINT" s3 "$@"
}

list_dirs() {
    # aws exits 1 when nothing is under the prefix yet: that is an empty list.
    { s3 ls "s3://${CH_BACKUP_BUCKET}/${CH_BACKUP_PREFIX}/$1" 2>/dev/null || true; } \
        | awk '$1 == "PRE" { sub(/\/$/, "", $2); print $2 }' | sort
}

for name in "$CLICKHOUSE_DATABASE" "$RESTORE_DATABASE"; do
    if ! [[ "$name" =~ ^[A-Za-z_][A-Za-z0-9_]*$ ]]; then
        log "Not a database name: ${name}"
        exit 1
    fi
done

backup="${1:-}"
if [ -z "$backup" ]; then
    chain=$(list_dirs "" | tail -n 1)
    [ -n "$chain" ] || { log "No backups under ${CH_BACKUP_PREFIX}/"; exit 1; }
    backup="${chain}/$(list_dirs "${chain}/" | tail -n 1)"
fi
if [[ "$backup" == *"'"* ]]; then
    log "Not a backup name: ${backup}"
    exit 1
fi

source="S3('${CH_BACKUP_ENDPOINT%/}/${CH_BACKUP_BUCKET}/${CH_BACKUP_PREFIX}/${backup}', '${CH_BACKUP_ACCESS_KEY}', '${CH_BACKUP_SECRET_KEY}')"
log "Restoring ${CH_BACKUP_PREFIX}/${backup} into ${RESTORE_DATABASE}"
id=$(query "RESTORE DATABASE ${CLICKHOUSE_DATABASE} AS ${RESTORE_DATABASE} FROM ${source} ASYNC FORMAT TSVRaw" | cut -f1)
while true; do
    status=$(query "SELECT status FROM system.backups WHERE id = '${id}' FORMAT TSVRaw")
    case "$status" in
        RESTORED) break ;;
        RESTORING|"") sleep 5 ;;
        *)
            log "Restore failed: $(query "SELECT status, error FROM system.backups WHERE id = '${id}' FORMAT TSVRaw")"
            exit 1
            ;;
    esac
done
log "Restored"

[ "$RESTORE_DATABASE" = "$CLICKHOUSE_DATABASE" ] && exit 0

# Rows in a table. Aggregating and Replacing tables are counted with FINAL:
# their stored row count depends on how far merges have got, which differs
# between the live and the restored copy of the same data.
count_rows() {
    local final=""
    [ "$2" = "MergeTree" ] || final=" FINAL"
    query "SELECT count() FROM $1${final} FORMAT TSVRaw"
}

failed=0
printf '%-28s %12s %12s\n' table restored live
while IFS=$'\t' read -r name engine; do
    restored=$(count_rows "${RESTORE_DATABASE}.${name}" "$engine")
    live=0
    if [ "$(query "EXISTS TABLE ${CLICKHOUSE_DATABASE}.${name} FORMAT TSVRaw")" = "1" ]; then
        live=$(count_rows "${CLICKHOUSE_DATABASE}.${name}" "$engine")
    fi
    mark=""
    if [ "$live" -gt 0 ] && [ "$restored" -eq 0 ]; then
        mark="EMPTY IN BACKUP"; failed=1
    elif [ "$RESTORE_EXPECT_EQUAL" = "1" ] && [ "$restored" != "$live" ]; then
        mark="DIFFERS"; failed=1
    fi
    printf '%-28s %12s %12s %s\n' "$name" "$restored" "$live" "$mark"
done < <(query "SELECT name, engine FROM system.tables
                WHERE database = '${RESTORE_DATABASE}' AND engine LIKE '%MergeTree'
                ORDER BY name FORMAT TSVRaw")

if [ "$failed" = "1" ]; then
    log "Restore check failed"
    exit 1
fi
log "Restore check passed"
