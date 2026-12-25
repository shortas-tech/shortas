#!/bin/bash
# Running it again changes nothing. Exits with
#   0  everything is in place
#   3  done, but some tables don't exist yet, so nobody could be given access
#      to them: run it again when the Management API has created them
#   *  failed
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")"

bash scripts/apply_migrations.sh
bash postgres.sh
