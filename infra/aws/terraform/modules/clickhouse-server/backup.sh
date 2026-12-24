#!/bin/bash
# Nightly backup, the same scheme as
# redirect/click-aggregator-api/scripts/backup_clickhouse.sh: a full backup on
# Sunday (or when there is none) starts a weekly chain under
# s3://bucket/clickhouse/<YYYYMMDD>/, other nights add an incremental one, and
# the newest 4 chains are kept. Data that moved to S3 is copied too, so a
# restore doesn't need the cold bucket.
set -euo pipefail
exec >> /var/log/clickhouse-backup.log 2>&1

source /etc/clickhouse-backup.env # BUCKET, REGION, SECRET_ID
BASE_URL="https://$BUCKET.s3.$REGION.amazonaws.com/clickhouse"
PASSWORD=$(aws secretsmanager get-secret-value --region "$REGION" --secret-id "$SECRET_ID" --query SecretString --output text)
KEEP_CHAINS=4

log() { echo "$(date -u +%Y-%m-%dT%H:%M:%SZ) $*"; }
trap 'log "Backup failed at line $LINENO"' ERR
# The password goes through the environment: arguments show in the process
# list. Queries may use the server's own role for S3 only where asked, as here.
q() {
    CLICKHOUSE_PASSWORD="$PASSWORD" clickhouse-client \
        --s3_allow_server_credentials_in_user_queries 1 --query "$1"
}
# Directory names under s3://bucket/clickhouse/$1, oldest first.
dirs() {
    { aws s3 ls "s3://$BUCKET/clickhouse/$1" 2>/dev/null || true; } \
        | awk '$1 == "PRE" { sub(/\/$/, "", $2); print $2 }' | sort
}

chain=$(dirs "" | tail -n 1)
if [ -z "$chain" ] || [ "$(date -u +%u)" = "7" ]; then
    chain=$(date -u +%Y%m%d)
fi
last=$(dirs "$chain/" | tail -n 1)
if [ -z "$last" ]; then
    name="$chain/full"
    settings=""
else
    name="$chain/incr-$(date -u +%Y%m%dT%H%M%S)"
    settings=" SETTINGS base_backup = S3('$BASE_URL/$chain/$last')"
fi

log "Backing up shortas to clickhouse/$name"
# A part move can remove a part the backup is still reading.
q "SYSTEM STOP MOVES"
trap 'q "SYSTEM START MOVES"' EXIT
q "BACKUP DATABASE shortas TO S3('$BASE_URL/$name')$settings" > /dev/null
log "Backup created"

excess=$(( $(dirs "" | wc -l) - KEEP_CHAINS ))
if [ "$excess" -gt 0 ]; then
    for old in $(dirs "" | head -n "$excess"); do
        log "Deleting old chain $old"
        aws s3 rm --recursive --quiet "s3://$BUCKET/clickhouse/$old/"
    done
fi
