#!/usr/bin/env bash
# Tests release/ against stand-ins for kubectl, helm, curl and ssh.
# Needs only git and jq, and changes nothing outside a temporary directory.
set -euo pipefail
here=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
T=$(mktemp -d)
trap 'rm -rf "$T"' EXIT
export T
mkdir -p "$T/bin" "$T/logs" "$T/repo/infra/hetzner-cluster/services" "$T/repo/infra/hetzner-cluster/environments/test"

# ── Stand-ins. They log what was changed to $T/log. ──────────────────────
# A cluster with one ConfigMap, and secrets, jobs and pods from files.
cat > "$T/bin/kubectl" <<'STUB'
#!/usr/bin/env bash
[ ! -e "$T/cluster-down" ] || { echo "connection to 10.0.0.1 refused" >&2; exit 1; }
map="$T/record.json"
exec 9> "$T/lock"; flock 9
case "$*" in
  *"get configmaps"*) if [ -e "$map" ]; then jq '{items: [.]}' "$map"; else echo '{"items": []}'; fi ;;
  *"create --filename -"*) [ ! -e "$map" ] || exit 1; jq '.metadata.resourceVersion = "1"' > "$map" ;;
  *"replace --filename -"*)
    new=$(cat)
    [ "$(jq -r .metadata.resourceVersion <<< "$new")" = "$(jq -r .metadata.resourceVersion "$map")" ] || exit 1
    jq '.metadata.resourceVersion |= (tonumber + 1 | tostring)' <<< "$new" > "$map" ;;
  *"patch configmap release"*)
    patch=$(while [ "$1" != --patch ]; do shift; done; echo "$2")
    jq --argjson patch "$patch" '. * $patch | .metadata.resourceVersion |= (tonumber + 1 | tostring)' "$map" > "$map.new" && mv "$map.new" "$map" ;;
  *"create --dry-run"*) cat "${@: -1}" ;;
  *"get secrets"*) cat "$T/secrets.json" ;;
  *"get job setup-"*) name=$(grep -o 'setup-[a-z]*' <<< "$*"); [ -e "$T/$name.json" ] || exit 1; cat "$T/$name.json" ;;
  *"get pods"*) cat "$T/pods.json" ;;
  *"get deployments"*) echo '{"items": []}' ;;
  *logs*) cat "$T/container.log" ;;
  *) echo "unexpected: kubectl $*" >&2; exit 1 ;;
esac
STUB
# history.json is what Helm knows. next holds the result of the next upgrade.
cat > "$T/bin/helm" <<'STUB'
#!/usr/bin/env bash
add() { jq --arg status "$1" --arg tag "$2" 'map(if .status == "deployed" and ($status == "deployed") then .status = "superseded" else . end) + [{revision: (length + 1), status: $status, tag: $tag}]' "$T/history.json" > "$T/h" && mv "$T/h" "$T/history.json"; }
revision() { while [ "$1" != --revision ]; do shift; done; echo "$2"; }
tag=$(grep -o 'image.tag=[0-9a-f]*' <<< "$*" | cut -d= -f2)
case "$*" in
  template*) sed "s/COMMIT/$tag/g" "$T/chart.json" ;;
  *"history services"*) [ "$(cat "$T/history.json")" != "[]" ] || { echo "release: not found" >&2; exit 1; }; cat "$T/history.json" ;;
  *"get values"*) jq --argjson r "$(revision "$@")" '{image: {tag: .[$r - 1].tag}}' "$T/history.json" ;;
  *"get manifest"*) sed "s/COMMIT/$(jq -r --argjson r "$(revision "$@")" '.[$r - 1].tag' "$T/history.json")/g" "$T/old-chart.json" ;;
  *"rollback services"*) echo "rollback" >> "$T/log"; add deployed "$(jq -r --argjson r "$(sed 's/.*rollback services \([0-9]*\).*/\1/' <<< "$*")" '.[$r - 1].tag' "$T/history.json")" ;;
  *"upgrade --install services"*)
    echo "upgrade" >> "$T/log"; sleep "$(cat "$T/seconds")"
    case "$(cat "$T/next")" in
      works) add deployed "$tag" ;;
      goes-back) before=$(jq -r 'map(select(.status == "deployed"))[-1].tag' "$T/history.json"); add failed "$tag"; add deployed "$before"; echo "node 10.0.0.1 is away" >&2; exit 1 ;;
      breaks) add failed "$tag"; add failed "$tag"; exit 1 ;;
    esac ;;
  *) echo "unexpected: helm $*" >&2; exit 1 ;;
esac
STUB
cat > "$T/bin/curl" <<'STUB'
#!/usr/bin/env bash
[ ! -e "$T/registry-down" ] || exit 7
case "$*" in
  *scope=*)
    # Like GitHub's: without a login it gives no token for private images
    if [ ! -e "$T/private" ] || [[ "$*" == *"--config $T/login"* ]]; then echo '{"token": "t"}'; else echo '{"errors": []}'; fi ;;
  *Authorization*) if grep -qF "/$(cat "$T/missing")/" <<< "$*"; then echo "HTTP/2 404"; else echo "HTTP/2 200"; fi ;;
  *) printf 'HTTP/2 401\r\nwww-authenticate: Bearer realm="https://registry/token",service="registry",scope="repository:x:pull"\r\n' ;;
esac
STUB
chmod +x "$T/bin/"*
export PATH="$T/bin:$PATH" RELEASE_CONFIG="$T/release.conf" RELEASE_SCRIPT="$here/release/release.sh"
unset GITHUB_ACTIONS GITHUB_OUTPUT

# ── A repository with two commits on main and one that isn't ─────────────
git() { command git -C "$T/repo" -c user.name=test -c user.email=test@example.com -c commit.gpgsign=false "$@"; }
git init -q --initial-branch main
echo one-server > "$T/repo/infra/hetzner-cluster/environments/test/stage"
touch "$T/repo/infra/hetzner-cluster/environments/test/services.yaml" "$T/repo/infra/hetzner-cluster/services/Chart.yaml"
git add -A
git commit -qm "First"
first=$(git rev-parse HEAD)
mkdir -p "$T/repo/api/migrations"
touch "$T/repo/api/migrations/002_more.sql"
git add -A
git commit -qm "Second"
second=$(git rev-parse HEAD)
command git clone -q --bare "$T/repo" "$T/server.git"
command git -C "$T/server.git" remote set-url origin "$T/repo"
git checkout -q -b elsewhere
git commit -q --allow-empty -m "Not on main"
elsewhere=$(git rev-parse HEAD)
command git -C "$T/server.git" fetch -q origin elsewhere
printf 'ENVIRONMENT=test\nREPOSITORY=%s\nLOGS=%s\nKUBECONFIG=/dev/null\nBEAT_SECONDS=0.2\nPOLL_SECONDS=0.3\n' "$T/server.git" "$T/logs" > "$T/release.conf"

deployment() { jq -nc --arg name "$1" --arg level "$2" '{kind: "Deployment", metadata: {name: $name}, spec: {replicas: 2, template: {spec: {containers: [{image: "registry/\($name):COMMIT",
  env: [{name: "LEVEL", value: $level}, {name: "KEPT", value: "x"}, {name: "PASSWORD", valueFrom: {secretKeyRef: {name: "redis", key: "password"}}}]}]}}}}'; }
reset() {
  rm -f "$T/record.json" "$T/registry-down" "$T/cluster-down" "$T"/setup-*.json
  : > "$T/log"; echo works > "$T/next"; echo 0 > "$T/seconds"; echo none > "$T/missing"
  { deployment api info; deployment pages info; } > "$T/old-chart.json"; cp "$T/old-chart.json" "$T/chart.json"
  jq -n --arg tag "$first" '[{revision: 1, status: "deployed", tag: $tag}]' > "$T/history.json"
  echo '{"items": [{"metadata": {"name": "redis"}, "data": {"password": "eA=="}}]}' > "$T/secrets.json"
  echo '{"items": []}' > "$T/pods.json"; echo "password-in-the-log from 10.0.0.1" > "$T/container.log"
}
gate() { code=0; out=$(SSH_ORIGINAL_COMMAND="$2" "$here/release/ssh.sh" "$1" 2>&1 < /dev/null) || code=$?; }
plan() { gate plan "plan $1"; id=$(sed -n 's/^ID of these changes: //p' <<< "$out"); }
release() { gate release "release $1 $2 ${3:-0}"; }
failures=0
ok() { # name, then a command that must succeed
  local name="$1"; shift
  if "$@"; then echo "ok    $name"; else echo "FAIL  $name"; failures=$((failures + 1)); sed 's/^/      | /' <<< "exit $code"$'\n'"$out"; fi
}
has() { grep -qF -- "$1" <<< "$out"; }
hasnt() { ! has "$1"; }
log_is() { [ "$(paste -sd ' ' "$T/log")" = "$1" ]; }

# ── What is shown ────────────────────────────────────────────────────────
reset
deployment api hidden-value > "$T/chart.json"
plan "$second"
ok "a plan works" [ "$code" = 0 ]
ok "and changes nothing" [ ! -s "$T/log" -a ! -e "$T/record.json" ]
ok "it names changed settings" has "change   Deployment/api: settings LEVEL"
ok "without their values" hasnt "hidden-value"
ok "what is removed" has "remove   Deployment/pages"
ok "the new commits" has "Second"
ok "and changes of databases" has "database change: api/migrations/002_more.sql"
before="$id"
plan "$second"
ok "the same changes have the same ID" [ "$id" = "$before" ]

# ── What is refused, without changing anything ───────────────────────────
plan "$elsewhere"
ok "a commit that isn't on main is refused" has "is not on main"
echo api > "$T/missing"; plan "$second"
ok "a missing image is named" has "isn't valid any more: api."
echo none > "$T/missing"; touch "$T/private"; plan "$second"
ok "without a login, private images are refused" has "isn't valid any more: api."
echo 'user = "u:secret-login"' > "$T/login"; echo "REGISTRY_LOGIN=$T/login" >> "$T/release.conf"; plan "$second"
ok "with a login they are found" [ "$code" = 0 -a -n "$id" ]
ok "which isn't shown" hasnt "secret-login"
sed -i 's#https://registry/token#https://elsewhere/token#' "$T/bin/curl"; plan "$second"
ok "and isn't sent to another server" has "isn't valid any more: api."
sed -i 's#https://elsewhere/token#https://registry/token#' "$T/bin/curl"; rm "$T/private"
echo '{"items": []}' > "$T/secrets.json"; plan "$second"
ok "a missing secret is named" has "Missing in the cluster: redis: password."
reset
touch "$T/registry-down"; plan "$second"
ok "without the registry, a new commit is refused" has "hasn't run here before"
plan "$first"
ok "but an earlier one can be released" [ -n "$id" ]
reset
touch "$T/cluster-down"; plan "$second"
ok "a cluster that doesn't answer is reported" [ "$code" = 1 ]
ok "without its address" hasnt "10.0.0.1"
reset
plan "$second"; approved="$id"
deployment api debug > "$T/chart.json"; release "$second" "$approved"
ok "other changes than the approved ones are refused" has "no longer the approved ones"
ok "and nothing is changed" [ ! -s "$T/log" -a ! -e "$T/record.json" ]

# ── The two keys ─────────────────────────────────────────────────────────
gate plan "release $second $approved 0"; ok "the key for plans can't release" [ "$code" = 2 ]
gate release "plan $second"; ok "the key for releases can't do anything else" [ "$code" = 2 ]
for asked in "" "bash" "plan main" "plan $second; id" "plan $second"$'\n'"id" "plan  $second" "plan --help"; do
  gate plan "$asked"; ok "refused: '${asked:0:12}…'" [ "$code" = 2 ]
done

# ── Releasing ────────────────────────────────────────────────────────────
reset
plan "$second"; release "$second" "$id"
ok "a release works" [ "$code" = 0 ]
ok "and says so" has "✓ test runs $second"
full="$out"
release "$second" "$id"
ok "asked again, it shows the same result" [ "$out" = "$full" ]
ok "and doesn't release twice" log_is upgrade
release "$second" "$id" 3
ok "or only the rest of it" [ "$out" = "$(tail -n +4 <<< "$full")" ]
plan "$first"
ok "going back is shown as that" has "this goes back by 1 commits"

reset
echo 3 > "$T/seconds"; plan "$second"
(SSH_ORIGINAL_COMMAND="release $second $id 0" timeout -s KILL 1 "$here/release/ssh.sh" release > /dev/null 2>&1) || true
ok "a release starts" log_is upgrade
first_id="$id"; plan "$first"; release "$first" "$id"
ok "a second one is refused meanwhile" has "Another release is running"
release "$second" "$first_id"
ok "without its connection a release goes on" has "✓ test runs $second"
ok "once" log_is upgrade

reset
jq -n --arg tag "$first" --arg new "$second" '[{revision: 1, status: "deployed", tag: $tag}, {revision: 2, status: "pending-upgrade", tag: $new}]' > "$T/history.json"
jq -n '{metadata: {name: "release", resourceVersion: "5"}, data: {commit: "x", id: "x", number: "4", state: "running", beat: "40", output: ""}}' > "$T/record.json"
plan "$second"; release "$second" "$id"
ok "after a release whose server was lost, the next one works" has "✓ test runs $second"
ok "and goes back first" log_is "rollback upgrade"

# ── What goes wrong ──────────────────────────────────────────────────────
reset
echo goes-back > "$T/next"
jq -n --arg image "r/cluster-setup:$second" '{spec: {template: {spec: {containers: [{image: $image}]}}}, status: {conditions: [{type: "Failed", status: "True"}]}}' > "$T/setup-clickhouse.json"
printf 'password-in-the-log from 10.0.0.1\n✓ Migration 001_a.sql applied\n✗ Migration 002_b.sql failed\n' > "$T/container.log"
plan "$second"; release "$second" "$id"
ok "a failed migration fails the release" [ "$code" = 1 ]
ok "it is named" has "Migration 002_b.sql failed"
ok "but not those that worked" hasnt "001_a"
ok "no service was changed" has "No service was changed. test runs $first"
ok "the log isn't shown" hasnt "password-in-the-log"
ok "but kept on the server" grep -rqF "password-in-the-log" "$T/logs"

reset
echo goes-back > "$T/next"; echo 4 > "$T/seconds"
jq -n --arg image "r/api:$second" '{items: [{metadata: {name: "api-1", labels: {app: "api"}}, spec: {containers: [{image: $image}]}, status: {containerStatuses: [{ready: false, state: {waiting: {reason: "CrashLoopBackOff"}}, lastState: {terminated: {exitCode: 3, reason: "Error"}}}]}}]}' > "$T/pods.json"
plan "$second"; release "$second" "$id"
ok "a service that doesn't start fails the release" [ "$code" = 1 ]
ok "it is named with the reason" has "api: stops with exit code 3 (Error)"
ok "all services went back" has "All services went back. test runs $first"
ok "no log and no address is shown" hasnt "10.0.0.1"

reset
echo breaks > "$T/next"; plan "$second"; release "$second" "$id"
ok "a failed way back is reported as urgent" has "Going back failed too"

# ── GitHub's side ────────────────────────────────────────────────────────
cat > "$T/bin/ssh" <<'STUB'
#!/usr/bin/env bash
address="${@: -2:1}" asked="${@: -1}"
echo "$address: $asked" >> "$T/asked"
[ "$address" != shortas-release@192.0.2.1 ] || { echo "connect to host 192.0.2.1 refused" >&2; exit 255; }
seen=${asked##* }
case "$(wc -l < "$T/asked")" in 1 | 2) printf 'one\ntwo\n'; exit 255 ;; esac
printf 'one\ntwo\nthree\n' | tail -n "+$((seen + 1))"; echo "✗ It failed." >&2; exit 1
STUB
chmod +x "$T/bin/ssh"
: > "$T/asked"
code=0; out=$(SERVERS=$'192.0.2.1 ssh-ed25519 A\n192.0.2.2 ssh-ed25519 A' SSH_KEY=k "$here/release/remote.sh" release "$second" "$id" 2>&1) || code=$?
ok "the next server is asked" grep -q '192.0.2.2: release' "$T/asked"
ok "after a break only the rest is shown" [ "$(grep -cE '^(one|two|three)$' <<< "$out")" = 3 ]
ok "the result is passed on" [ "$code" = 1 ]
ok "with its reason" has "✗ It failed."
ok "without addresses" hasnt "192.0.2"
: > "$T/asked"; code=0; out=$(SERVERS='192.0.2.2 ssh-ed25519 A' SSH_KEY=k "$here/release/remote.sh" release "$second" "" 2>&1) || code=$?
ok "without the ID of the changes, nothing is asked" [ "$code" = 2 -a ! -s "$T/asked" ]

[ "$failures" = 0 ] || { echo "$failures failed"; exit 1; }
echo "all passed"
