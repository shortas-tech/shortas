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
# With CLICKHOUSE_REPLICATED=1 the restored tables are replicated, as
# apply_migrations.sh makes them. Other copies then get them from this one.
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
CLICKHOUSE_REPLICATED="${CLICKHOUSE_REPLICATED:-0}"

: "${CH_BACKUP_ENDPOINT:?}"
: "${CH_BACKUP_BUCKET:?}"
CH_BACKUP_ACCESS_KEY="${CH_BACKUP_ACCESS_KEY:-}"
CH_BACKUP_SECRET_KEY="${CH_BACKUP_SECRET_KEY:-}"
CH_BACKUP_PREFIX="${CH_BACKUP_PREFIX:-clickhouse}"
CH_BACKUP_REGION="${CH_BACKUP_REGION:-us-east-1}"

# Without keys, this script and the ClickHouse server both use the role of the
# machine they run on. The server does so only where a query allows it, and
# never for users' own queries.
server_role=""
if [ -z "$CH_BACKUP_ACCESS_KEY$CH_BACKUP_SECRET_KEY" ]; then
    server_role="?s3_allow_server_credentials_in_user_queries=1"
elif [ -z "$CH_BACKUP_ACCESS_KEY" ] || [ -z "$CH_BACKUP_SECRET_KEY" ]; then
    echo "Set both CH_BACKUP_ACCESS_KEY and CH_BACKUP_SECRET_KEY, or neither to use the machine's role" >&2
    exit 1
fi

# ", 'key', 'secret'" for ClickHouse's S3(...), or nothing with a role.
credentials=""
[ -z "$CH_BACKUP_ACCESS_KEY" ] || credentials=", '${CH_BACKUP_ACCESS_KEY}', '${CH_BACKUP_SECRET_KEY}'"

log() { echo "$(date -u +%Y-%m-%dT%H:%M:%SZ) $*"; }
trap 'log "Restore failed at line ${LINENO}"' ERR

query() {
    curl -sSf "http://${CLICKHOUSE_HOST}:${CLICKHOUSE_PORT}/${server_role}" \
        -H "X-ClickHouse-User: ${CLICKHOUSE_USER}" \
        -H "X-ClickHouse-Key: ${CLICKHOUSE_PASSWORD}" \
        --data-binary "$1"
}

s3() {
    if [ -z "$CH_BACKUP_ACCESS_KEY" ]; then
        AWS_DEFAULT_REGION="$CH_BACKUP_REGION" aws --endpoint-url "$CH_BACKUP_ENDPOINT" s3 "$@"
        return
    fi
    AWS_ACCESS_KEY_ID="$CH_BACKUP_ACCESS_KEY" AWS_SECRET_ACCESS_KEY="$CH_BACKUP_SECRET_KEY" \
        AWS_DEFAULT_REGION="$CH_BACKUP_REGION" aws --endpoint-url "$CH_BACKUP_ENDPOINT" s3 "$@"
}

list_dirs() {
    # aws exits 1 when nothing is under the prefix yet: that is an empty list.
    { s3 ls "s3://${CH_BACKUP_BUCKET}/${CH_BACKUP_PREFIX}/$1" 2>/dev/null || true; } \
        | awk '$1 == "PRE" { sub(/\/$/, "", $2); print $2 }' | sort
}

# The newest finished backup of chain $1, or nothing. ClickHouse writes
# .backup last, so one without it was cut off, such as by a restart.
newest_backup() {
    local name
    while read -r name; do
        if s3 ls "s3://${CH_BACKUP_BUCKET}/${CH_BACKUP_PREFIX}/$1/${name}/.backup" >/dev/null 2>&1; then
            echo "$1/${name}"
            return
        fi
    done < <(list_dirs "$1/" | sort -r)
}

for name in "$CLICKHOUSE_DATABASE" "$RESTORE_DATABASE"; do
    if ! [[ "$name" =~ ^[A-Za-z_][A-Za-z0-9_]*$ ]]; then
        log "Not a database name: ${name}"
        exit 1
    fi
done

backup="${1:-}"
if [ -z "$backup" ]; then
    while read -r chain; do
        backup=$(newest_backup "$chain")
        [ -z "$backup" ] || break
    done < <(list_dirs "" | sort -r)
    [ -n "$backup" ] || { log "No finished backups under ${CH_BACKUP_PREFIX}/"; exit 1; }
fi
if [[ "$backup" == *"'"* ]]; then
    log "Not a backup name: ${backup}"
    exit 1
fi

source="S3('${CH_BACKUP_ENDPOINT%/}/${CH_BACKUP_BUCKET}/${CH_BACKUP_PREFIX}/${backup}'${credentials})"
log "Restoring ${CH_BACKUP_PREFIX}/${backup} into ${RESTORE_DATABASE}"
settings=""
if [ "$CLICKHOUSE_REPLICATED" = "1" ]; then
    # RESTORE would give the new database the place of the live one in the Keeper,
    # which is taken. So it is created here, with a place of its own.
    query "CREATE DATABASE ${RESTORE_DATABASE} ENGINE = Replicated('/clickhouse/databases/${RESTORE_DATABASE}', '{shard}', '{replica}')" >/dev/null
    settings=" SETTINGS allow_different_database_def = 1"
fi
id=$(query "RESTORE DATABASE ${CLICKHOUSE_DATABASE} AS ${RESTORE_DATABASE} FROM ${source}${settings} ASYNC FORMAT TSVRaw" | cut -f1)
while true; do
    status=$(query "SELECT status FROM system.backups WHERE id = '${id}' FORMAT TSVRaw")
    case "$status" in
        RESTORED) break ;;
        RESTORING|"") sleep 5 ;;
        *)
            log "Restore failed: $(query "SELECT status, splitByString(', Stack trace', error)[1] FROM system.backups WHERE id = '${id}' FORMAT TSVRaw")"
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
    [[ "$2" =~ ^(Replicated)?MergeTree$ ]] || final=" FINAL"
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
