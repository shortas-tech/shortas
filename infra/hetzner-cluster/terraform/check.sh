#!/usr/bin/env bash
# Checks the formatting, validates all parts and runs their tests. Hetzner is
# mocked, so it needs no account.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")"
terraform fmt -check -diff -recursive
for part in platform backups servers; do
  echo "== $part"
  terraform -chdir="$part" init -backend=false -input=false > /dev/null
  terraform -chdir="$part" validate
  terraform -chdir="$part" test
done
