#!/bin/bash

# Back up the analytics database to S3 with ClickHouse's own BACKUP.
#
# Backups form weekly chains:
#   s3://$CH_BACKUP_BUCKET/$CH_BACKUP_PREFIX/<YYYYMMDD of the full>/full
#                                           .../incr-<YYYYMMDDTHHMMSS>
# A new chain starts with a full backup on $BACKUP_FULL_WEEKDAY (7 = Sunday),
# when the newest chain is 7 days old (Sunday's run failed), when no chain
# exists yet, or when BACKUP_FULL=1. Other runs make an
# incremental backup on top of the newest backup of the newest chain.
# The newest $BACKUP_KEEP_CHAINS chains are kept; older ones are deleted whole,
# since an incremental backup is useless without the ones before it.
# Two weekly chains hold deleted data for at most 14 days, which the privacy
# policy promises. Don't keep more.
# A backup that was cut off is never built on.
#
# Part moves between volumes are paused while the backup runs: a move can
# remove a part the backup is still reading.
#
# Needs curl and the aws CLI (for listing and deleting backups).
# Credentials go in HTTP headers; ClickHouse hides the S3 keys in its logs.
# On AWS leave the S3 keys out: the instance's role is used instead.

set -euo pipefail

CLICKHOUSE_HOST="${CLICKHOUSE_HOST:-localhost}"
CLICKHOUSE_PORT="${CLICKHOUSE_PORT:-8123}"
CLICKHOUSE_USER="${CLICKHOUSE_USER:-default}"
CLICKHOUSE_PASSWORD="${CLICKHOUSE_PASSWORD:-}"
CLICKHOUSE_DATABASE="${CLICKHOUSE_DATABASE:-shortas}"

: "${CH_BACKUP_ENDPOINT:?e.g. https://nbg1.your-objectstorage.com}"
: "${CH_BACKUP_BUCKET:?}"
CH_BACKUP_ACCESS_KEY="${CH_BACKUP_ACCESS_KEY:-}"
CH_BACKUP_SECRET_KEY="${CH_BACKUP_SECRET_KEY:-}"
CH_BACKUP_PREFIX="${CH_BACKUP_PREFIX:-clickhouse}"
CH_BACKUP_REGION="${CH_BACKUP_REGION:-us-east-1}"
BACKUP_KEEP_CHAINS="${BACKUP_KEEP_CHAINS:-2}"
BACKUP_FULL_WEEKDAY="${BACKUP_FULL_WEEKDAY:-7}"
BACKUP_FULL="${BACKUP_FULL:-0}"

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
trap 'log "Backup failed at line ${LINENO}"' ERR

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

# ClickHouse's S3(...) destination for a path under the prefix.
destination() {
    printf "S3('%s/%s/%s/%s'%s)" "${CH_BACKUP_ENDPOINT%/}" "$CH_BACKUP_BUCKET" \
        "$CH_BACKUP_PREFIX" "$1" "$credentials"
}

# Directory names directly under s3://bucket/prefix/$1, oldest first.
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

for value in "$CH_BACKUP_ENDPOINT" "$CH_BACKUP_BUCKET" "$CH_BACKUP_PREFIX" "$CH_BACKUP_ACCESS_KEY" "$CH_BACKUP_SECRET_KEY"; do
    if [[ "$value" == *"'"* ]]; then
        log "Backup settings must not contain a single quote"
        exit 1
    fi
done

chain=$(list_dirs "" | tail -n 1)
now=$(date -u +%Y%m%dT%H%M%S)
week_ago=$(date -u -d "@$(( $(date +%s) - 7 * 86400 ))" +%Y%m%d)
if [ "$BACKUP_FULL" = "1" ] || [ -z "$chain" ] || [[ ! "$chain" > "$week_ago" ]] || [ "$(date -u +%u)" = "$BACKUP_FULL_WEEKDAY" ]; then
    # If a chain was started today already, keep adding to it.
    chain=$(date -u +%Y%m%d)
fi
base=$(newest_backup "$chain")
if [ -n "$base" ]; then
    name="${chain}/incr-${now}"
else
    # A new chain, also when the newest has no finished backup to build on.
    chain=$(date -u +%Y%m%d)
    name="${chain}/full"
    # Its place is taken when today's was cut off.
    [ -z "$(list_dirs "${chain}/")" ] || name="${chain}/full-${now}"
fi

settings=""
if [ -n "$base" ]; then
    settings=" SETTINGS base_backup = $(destination "$base")"
fi

log "Backing up ${CLICKHOUSE_DATABASE} to ${CH_BACKUP_PREFIX}/${name}${base:+ (on top of ${base})}"

query "SYSTEM STOP MOVES" >/dev/null
trap 'query "SYSTEM START MOVES" >/dev/null || log "Could not start moves again: run SYSTEM START MOVES"' EXIT

id=$(query "BACKUP DATABASE ${CLICKHOUSE_DATABASE} TO $(destination "$name")${settings} ASYNC FORMAT TSVRaw" | cut -f1)
while true; do
    status=$(query "SELECT status FROM system.backups WHERE id = '${id}' FORMAT TSVRaw")
    case "$status" in
        BACKUP_CREATED) break ;;
        CREATING_BACKUP|"") sleep 5 ;;
        *)
            log "Backup failed: $(query "SELECT status, splitByString(', Stack trace', error)[1] FROM system.backups WHERE id = '${id}' FORMAT TSVRaw")"
            exit 1
            ;;
    esac
done
log "Backup created: $(query "SELECT num_files, formatReadableSize(total_size) FROM system.backups WHERE id = '${id}' FORMAT TSVRaw" | tr '\t' ' ') (files, size)"

# Keep the newest chains; delete older ones whole.
mapfile -t chains < <(list_dirs "")
excess=$(( ${#chains[@]} - BACKUP_KEEP_CHAINS ))
for (( i = 0; i < excess; i++ )); do
    log "Deleting old chain ${chains[$i]}"
    s3 rm --recursive --quiet "s3://${CH_BACKUP_BUCKET}/${CH_BACKUP_PREFIX}/${chains[$i]}/"
done
