#!/bin/bash
# Validates every root, or runs the modules' tests. Needs no AWS account.
#   ./check.sh validate|test
set -euo pipefail
cd "$(dirname "$0")"
export TF_PLUGIN_CACHE_DIR="${TF_PLUGIN_CACHE_DIR:-$HOME/.terraform.d/plugin-cache}"
mkdir -p "$TF_PLUGIN_CACHE_DIR"

case "${1:-}" in
  validate) directories=(bootstrap environments/{dev,prod}/{platform,services}) ;;
  test) directories=(modules/{identity,platform,services}) ;;
  *) echo "usage: $0 validate|test" >&2; exit 2 ;;
esac

for directory in "${directories[@]}"; do
  echo "== $directory"
  terraform -chdir="$directory" init -backend=false -input=false > /dev/null
  terraform -chdir="$directory" "$1"
done
