#!/bin/bash

# Back up the analytics database to S3 with ClickHouse's own BACKUP.
#
# Backups form weekly chains:
#   s3://$CH_BACKUP_BUCKET/$CH_BACKUP_PREFIX/<YYYYMMDD of the full>/full
#                                           .../incr-<YYYYMMDDTHHMMSS>
# A new chain starts with a full backup on $BACKUP_FULL_WEEKDAY (7 = Sunday),
# when no chain exists yet, or when BACKUP_FULL=1. Other runs make an
# incremental backup on top of the newest backup of the newest chain.
# The newest $BACKUP_KEEP_CHAINS chains are kept; older ones are deleted whole,
# since an incremental backup is useless without the ones before it.
#
# Part moves between volumes are paused while the backup runs: a move can
# remove a part the backup is still reading.
#
# Needs curl and the aws CLI (for listing and deleting backups).
# Credentials go in HTTP headers; ClickHouse hides the S3 keys in its logs.

set -euo pipefail

CLICKHOUSE_HOST="${CLICKHOUSE_HOST:-localhost}"
CLICKHOUSE_PORT="${CLICKHOUSE_PORT:-8123}"
CLICKHOUSE_USER="${CLICKHOUSE_USER:-default}"
CLICKHOUSE_PASSWORD="${CLICKHOUSE_PASSWORD:-}"
CLICKHOUSE_DATABASE="${CLICKHOUSE_DATABASE:-shortas}"

: "${CH_BACKUP_ENDPOINT:?e.g. https://nbg1.your-objectstorage.com}"
: "${CH_BACKUP_BUCKET:?}"
: "${CH_BACKUP_ACCESS_KEY:?}"
: "${CH_BACKUP_SECRET_KEY:?}"
CH_BACKUP_PREFIX="${CH_BACKUP_PREFIX:-clickhouse}"
CH_BACKUP_REGION="${CH_BACKUP_REGION:-us-east-1}"
BACKUP_KEEP_CHAINS="${BACKUP_KEEP_CHAINS:-4}"
BACKUP_FULL_WEEKDAY="${BACKUP_FULL_WEEKDAY:-7}"
BACKUP_FULL="${BACKUP_FULL:-0}"

log() { echo "$(date -u +%Y-%m-%dT%H:%M:%SZ) $*"; }
trap 'log "Backup failed at line ${LINENO}"' ERR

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

# ClickHouse's S3(...) destination for a path under the prefix.
destination() {
    printf "S3('%s/%s/%s/%s', '%s', '%s')" "${CH_BACKUP_ENDPOINT%/}" "$CH_BACKUP_BUCKET" \
        "$CH_BACKUP_PREFIX" "$1" "$CH_BACKUP_ACCESS_KEY" "$CH_BACKUP_SECRET_KEY"
}

# Directory names directly under s3://bucket/prefix/$1, oldest first.
list_dirs() {
    # aws exits 1 when nothing is under the prefix yet: that is an empty list.
    { s3 ls "s3://${CH_BACKUP_BUCKET}/${CH_BACKUP_PREFIX}/$1" 2>/dev/null || true; } \
        | awk '$1 == "PRE" { sub(/\/$/, "", $2); print $2 }' | sort
}

for value in "$CH_BACKUP_ENDPOINT" "$CH_BACKUP_BUCKET" "$CH_BACKUP_PREFIX" "$CH_BACKUP_ACCESS_KEY" "$CH_BACKUP_SECRET_KEY"; do
    if [[ "$value" == *"'"* ]]; then
        log "Backup settings must not contain a single quote"
        exit 1
    fi
done

chain=$(list_dirs "" | tail -n 1)
now=$(date -u +%Y%m%dT%H%M%S)
if [ "$BACKUP_FULL" = "1" ] || [ -z "$chain" ] || [ "$(date -u +%u)" = "$BACKUP_FULL_WEEKDAY" ]; then
    chain=$(date -u +%Y%m%d)
    if [ -n "$(list_dirs "${chain}/")" ]; then
        # A chain started today already: keep adding to it.
        base="${chain}/$(list_dirs "${chain}/" | tail -n 1)"
        name="${chain}/incr-${now}"
    else
        base=""
        name="${chain}/full"
    fi
else
    base="${chain}/$(list_dirs "${chain}/" | tail -n 1)"
    name="${chain}/incr-${now}"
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
            log "Backup failed: $(query "SELECT status, error FROM system.backups WHERE id = '${id}' FORMAT TSVRaw")"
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
