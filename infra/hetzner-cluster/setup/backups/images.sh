#!/usr/bin/env bash
# Copies the images of links to the backups, or back with:
#   images.sh restore [moment, such as 2027-01-31T12:00:00Z]
# That brings back what is missing or different, and deletes nothing.
set -euo pipefail

export RCLONE_CONFIG_BACKUPS_TYPE=s3 RCLONE_CONFIG_BACKUPS_PROVIDER=Other RCLONE_CONFIG_BACKUPS_ENV_AUTH=false
export RCLONE_CONFIG_BACKUPS_ENDPOINT="$BACKUPS_ENDPOINT" RCLONE_CONFIG_BACKUPS_REGION="$BACKUPS_REGION"
export RCLONE_CONFIG_BACKUPS_ACCESS_KEY_ID="$AWS_ACCESS_KEY_ID" RCLONE_CONFIG_BACKUPS_SECRET_ACCESS_KEY="$AWS_SECRET_ACCESS_KEY"
export RCLONE_CONFIG_IMAGES_TYPE=s3 RCLONE_CONFIG_IMAGES_PROVIDER=Other RCLONE_CONFIG_IMAGES_ENV_AUTH=false
export RCLONE_CONFIG_IMAGES_ENDPOINT="$IMAGES_ENDPOINT" RCLONE_CONFIG_IMAGES_REGION="$IMAGES_REGION"
export RCLONE_CONFIG_IMAGES_ACCESS_KEY_ID="$IMAGES_ACCESS_KEY" RCLONE_CONFIG_IMAGES_SECRET_ACCESS_KEY="$IMAGES_SECRET_KEY"
export RCLONE_CONFIG=/dev/null RCLONE_S3_NO_CHECK_BUCKET=true
unset AWS_ACCESS_KEY_ID AWS_SECRET_ACCESS_KEY

copy="backups:$BACKUPS_BUCKET/images" live="images:$IMAGES_BUCKET"
if [ "${1:-}" = restore ]; then
  # Not as an option of the command: that would apply to the images, too.
  [ -z "${2:-}" ] || export RCLONE_CONFIG_BACKUPS_VERSION_AT="$2"
  rclone copy --stats-one-line --verbose "$copy" "$live"
  exit 0
fi

# An empty bucket is more likely a mistake than what anybody wants.
if [ -z "$(rclone lsf --max-depth 1 "$live" | head -n 1)" ] && [ -n "$(rclone lsf --max-depth 1 "$copy" | head -n 1)" ]; then
  echo "There are no images any more, but there are backups of some. Nothing was changed." >&2
  exit 1
fi
rclone sync --fast-list --stats-one-line --verbose "$live" "$copy"
date -u | rclone rcat "backups:$BACKUPS_BUCKET/images-finished"
