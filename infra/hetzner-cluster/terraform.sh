#!/usr/bin/env bash
# Runs Terraform for one environment, always with its own state and values.
# Usage: terraform.sh <environment> platform|backups|servers <command of Terraform>
#   such as: terraform.sh production platform plan
#
# Needs in the environment, all from Hetzner's Console:
#   BACKUPS_ACCESS_KEY, BACKUPS_SECRET_KEY   Object Storage, project of the backups
#   STORAGE_ACCESS_KEY, STORAGE_SECRET_KEY   Object Storage, project of the environment
#   HCLOUD_TOKEN                             API token of the project of the environment
# "backups" needs only the first two, and "servers" those and the token. "servers"
# are cloud servers paid by the hour, for rehearsals: see rehearsal/.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")"

environment="${1:-}" part="${2:-}" command="${3:-}"
folder="environments/$environment"
if [[ ! "$environment" =~ ^[a-z0-9-]+$ || ! "$part" =~ ^(platform|backups|servers)$ || -z "$command" ]]; then
  echo "usage: $0 <environment> platform|backups|servers <command>" >&2
  exit 2
fi
shift 3

need() { [ -n "${!1:-}" ] || { echo "$1 is missing. The top of $0 says where to get it." >&2; exit 2; }; }
need BACKUPS_ACCESS_KEY
need BACKUPS_SECRET_KEY
value() { sed -nE "s/^$1 *= *\"([^\"]+)\".*/\1/p" "$folder/backups.tfvars"; }
name=$(value name) location=$(value backup_location)
[[ -n "$name" && -n "$location" ]] || { echo "$folder/backups.tfvars needs name and backup_location" >&2; exit 2; }

files=(-var-file="$PWD/$folder/$part.tfvars")
if [ "$part" = platform ]; then
  for key in STORAGE_ACCESS_KEY STORAGE_SECRET_KEY HCLOUD_TOKEN; do need "$key"; done
  export MINIO_USER="$STORAGE_ACCESS_KEY" MINIO_PASSWORD="$STORAGE_SECRET_KEY"
  # Not in the repository, which is public.
  servers="$folder/servers.tfvars.json"
  [ -f "$servers" ] || { echo "$servers is missing: {\"servers\": {\"<name>\": \"<public IPv4 address>\"}}" >&2; exit 2; }
  files+=(-var-file="$PWD/$servers")
elif [ "$part" = servers ]; then
  need HCLOUD_TOKEN
else
  export MINIO_USER="$BACKUPS_ACCESS_KEY" MINIO_PASSWORD="$BACKUPS_SECRET_KEY"
fi

# The state of every environment and part is a file of its own.
export AWS_ACCESS_KEY_ID="$BACKUPS_ACCESS_KEY" AWS_SECRET_ACCESS_KEY="$BACKUPS_SECRET_KEY"
export AWS_ENDPOINT_URL_S3="${STATE_ENDPOINT:-https://$location.your-objectstorage.com}"
export TF_DATA_DIR="$PWD/terraform/$part/.terraform/$environment"
terraform -chdir="terraform/$part" init -input=false -reconfigure \
  -backend-config="bucket=$name-state" -backend-config="region=$location" \
  -backend-config="key=$environment/$part.tfstate" > /dev/null

case "$command" in
  plan | apply | destroy | import | refresh | console) set -- "${files[@]}" "$@" ;;
esac
exec terraform -chdir="terraform/$part" "$command" "$@"
