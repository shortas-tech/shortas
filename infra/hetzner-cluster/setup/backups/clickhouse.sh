#!/usr/bin/env bash
# Backs up ClickHouse. Or with arguments:
#   clickhouse.sh restore beside [backup]    into the database shortas_restored
#   clickhouse.sh restore replace [backup]   into shortas, which must not exist
#   clickhouse.sh remove                     deletes shortas_restored
# The scripts are shared with the other deployments. This chooses the copy.
set -euo pipefail

export CH_BACKUP_ENDPOINT="$BACKUPS_ENDPOINT" CH_BACKUP_BUCKET="$BACKUPS_BUCKET" CH_BACKUP_REGION="$BACKUPS_REGION"
export CH_BACKUP_ACCESS_KEY="$AWS_ACCESS_KEY_ID" CH_BACKUP_SECRET_KEY="$AWS_SECRET_ACCESS_KEY"
# A chain is replaced after a week and then stays in the bucket for 4 days. With
# a second chain, deleted data would be kept for more than the promised 14 days.
export BACKUP_KEEP_CHAINS=1 CLICKHOUSE_REPLICATED=1

# The first copy that is up and not behind. All have the same data.
for try in 1 2 3 4 5 6; do
  for ((copy = 0; copy < COPIES; copy++)); do
    host="clickhouse-$copy.clickhouse-copies"
    if curl -sS --fail --max-time 10 --output /dev/null "http://$host:8123/replicas_status"; then
      export CLICKHOUSE_HOST="$host"
      case "${1:-} ${2:-}" in
        " ") exec bash /app/scripts/backup_clickhouse.sh ;;
        "restore beside") RESTORE_DATABASE=shortas_restored exec bash /app/scripts/restore_clickhouse.sh "${@:3}" ;;
        "restore replace") RESTORE_DATABASE=shortas exec bash /app/scripts/restore_clickhouse.sh "${@:3}" ;;
        "remove ") exec curl -sS --fail-with-body "http://$host:8123/" -H "X-ClickHouse-Key: $CLICKHOUSE_PASSWORD" --data-binary "DROP DATABASE IF EXISTS shortas_restored SYNC" ;;
        *) echo "usage: clickhouse.sh [restore beside|replace [backup] | remove]" >&2; exit 2 ;;
      esac
    fi
  done
  sleep $((try * 5))
done
echo "No copy of ClickHouse is up and complete" >&2
exit 1
