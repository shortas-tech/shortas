#!/usr/bin/env bash
# Removes routes from the click router that were deleted in the management
# API but never left the router (the router API's delete looked them up under
# the wrong key before this fix shipped).
#
# Run on the host, after deploying the fixed click-router-api:
#   infra/hetzner/prune-deleted-routes.sh            # list what would go
#   infra/hetzner/prune-deleted-routes.sh --apply    # delete them
#
# A router entry is removed only when its domain is one the management API
# knows and no route of any switch in the API has its link. Custom-domain
# pages (switch "internal") and ACME challenges are never touched. Deletes go
# through the router API, so router caches are invalidated as usual.
#
# Overrides: MONGO_CONTAINER, PG_CONTAINER (shortas-postgres on
# hetzner-budget), PG_DB, ROUTER_API_URL.
set -euo pipefail

apply=false
[[ "${1:-}" == "--apply" ]] && apply=true

MONGO_CONTAINER=${MONGO_CONTAINER:-shortas-mongo}
PG_CONTAINER=${PG_CONTAINER:-shortas-api-postgres}
ROUTER_API_URL=${ROUTER_API_URL:-http://localhost:5810}

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

# Router entries: switch, domain, URI-encoded path, link (tab-separated).
docker exec "$MONGO_CONTAINER" sh -c 'mongosh --quiet -u "$MONGO_INITDB_ROOT_USERNAME" -p "$MONGO_INITDB_ROOT_PASSWORD" --authenticationDatabase admin shortas --eval "
  db.core_routes_main.find({switch: {\$ne: \"internal\"}, link: /%2F/}, {switch: 1, link: 1}).forEach(d => {
    const i = d.link.indexOf(\"%2F\");
    print([d.switch, d.link.slice(0, i), encodeURIComponent(d.link.slice(i + 3)), d.link].join(\"\t\"));
  })"' > "$work/router.tsv"

# What the management API has: known domains, and every route link.
pg() {
  docker exec "$PG_CONTAINER" sh -c "psql -U \"\$POSTGRES_USER\" -d \"${PG_DB:-\$POSTGRES_DB}\" -Atc \"$1\""
}
pg "SELECT name FROM route_domains" | sort -u > "$work/domains.txt"
pg "SELECT DISTINCT d.name || '%2F' || r.link FROM routes r JOIN route_domains d ON d.id = r.domain_id" \
  | sort -u > "$work/links.txt"

[[ -s "$work/domains.txt" ]] || { echo "No route domains found in $PG_CONTAINER; refusing to continue." >&2; exit 1; }

awk -F'\t' 'FNR == NR { known[$0] = 1; next } FILENAME ~ /links/ { has[$0] = 1; next }
            ($2 in known) && !($4 in has)' \
  "$work/domains.txt" "$work/links.txt" "$work/router.tsv" > "$work/stale.tsv"

total=$(wc -l < "$work/router.tsv")
stale=$(wc -l < "$work/stale.tsv")
echo "Router entries checked: $total; deleted in the API but still in the router: $stale"
cut -f1,4 "$work/stale.tsv" | sed 's/^/  /'

if ! $apply; then
  [[ "$stale" -gt 0 ]] && echo "Dry run. Re-run with --apply to delete them."
  exit 0
fi

failed=0
while IFS=$'\t' read -r switch domain path link; do
  code=$(curl -s -o /dev/null -w '%{http_code}' -X DELETE "$ROUTER_API_URL/v1/routes/$switch/$domain/$path")
  if [[ "$code" =~ ^2 ]]; then
    echo "deleted  $switch $link"
  else
    echo "FAILED   $switch $link (HTTP $code)" >&2
    failed=$((failed + 1))
  fi
done < "$work/stale.tsv"

[[ "$failed" -eq 0 ]] || { echo "$failed deletes failed" >&2; exit 1; }
