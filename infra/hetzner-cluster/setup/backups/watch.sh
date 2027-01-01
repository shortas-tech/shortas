#!/usr/bin/env bash
# Looks at the files in the bucket of the backups every 20 minutes and serves
# how old they are as metrics on port 8080. It trusts only what is in the bucket.
set -euo pipefail
export AWS_ENDPOINT_URL="$BACKUPS_ENDPOINT" AWS_DEFAULT_REGION="$BACKUPS_REGION"
mkdir -p /tmp/www
busybox-extras httpd -p 8080 -h /tmp/www

s3api() { aws s3api "$@" --bucket "$BACKUPS_BUCKET" --output text; }
# Lines of "<time> <key>", newest first. A text query of an empty list is None.
files() { s3api list-objects-v2 --prefix "$1" --query 'Contents[].[LastModified,Key]' | awk '$2 != ""' | sort -r; }
content() { aws s3 cp --quiet "s3://$BACKUPS_BUCKET/$1" -; }
seconds() { date -u -d "$(cut -c 1-19 <<< "$1" | tr T ' ')" +%s; }
# The newest file for which the check, if there is one, says that it is good.
newest() { # name, prefix, pattern, check
  local time key
  while read -r time key; do
    [[ "$key" =~ $3 ]] || continue
    if [ -n "${4:-}" ] && ! grep -qE "$4" <<< "$(content "$key")"; then continue; fi
    echo "shortas_backup_newest_timestamp_seconds{backup=\"$1\"} $(seconds "$time")"
    return
  done < <(files "$2")
  # Never: as old as can be.
  echo "shortas_backup_newest_timestamp_seconds{backup=\"$1\"} 0"
}
# The oldest file, also of those that were deleted and are still kept.
oldest() {
  local time
  if [ "$1" = images ]; then
    # Images live on, so what counts is when one was deleted.
    time=$(s3api list-object-versions --prefix images/ --query 'DeleteMarkers[].[LastModified]' | grep -v None | sort | head -n 1 || true)
  else
    time=$(s3api list-object-versions --prefix "$1/" --query 'Versions[].[LastModified,Key]' | awk '$2 != "" && $2 !~ /\/\.pbm[^\/]*$/ { print $1 }' | sort | head -n 1 || true)
  fi
  [ -z "$time" ] || echo "shortas_backup_oldest_timestamp_seconds{backup=\"$1\"} $(seconds "$time")"
}

while true; do
  # Without an answer the metrics stay as they were, and their age raises an alert.
  if aws s3api head-bucket --bucket "$BACKUPS_BUCKET" > /dev/null && {
    newest postgres postgres/ '/base/[^/]+/backup\.info$' '^status=DONE'
    newest mongodb mongodb/ '/[^/]+Z\.pbm\.json$' '"status": *"done"'
    newest mongodb-changes mongodb/pbmPitr/ .
    newest clickhouse clickhouse/ '/\.backup$'
    newest images images-finished .
    newest cluster etcd/ .
    for name in postgres mongodb clickhouse images etcd; do oldest "$name"; done
    echo "shortas_backup_checked_timestamp_seconds $(date +%s)"
  } > /tmp/metrics; then
    mv /tmp/metrics /tmp/www/metrics
    sleep 1200
  else
    sleep 60
  fi
done
