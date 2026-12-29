#!/bin/bash
# Tests release.sh against stand-ins for aws, docker, terraform and curl.
# Changes nothing outside a temporary directory, and needs only git and jq.
set -euo pipefail
scripts=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
T=$(mktemp -d)
trap 'rm -rf "$T"' EXIT
export T
mkdir -p "$T/bin" "$T/repo/infra/aws/scripts" "$T/repo/workers/notification-templates"

# ── Stand-ins. They log what was changed to $T/log. ──────────────────────
cat > "$T/bin/aws" <<'STUB'
#!/bin/bash
arg() { local want="$1"; shift; while [ $# -gt 0 ]; do [ "$1" != "$want" ] || { echo "$2"; return; }; shift; done; }
case "$1 $2" in
  "sts get-caller-identity") echo 123456789012 ;;
  "s3 cp") if [[ "$*" == *platform.json* ]]; then cp "$T/platform.json" "${@: -1}"; else echo templates >> "$T/log"; fi ;;
  "s3 sync") ;;
  "ecr get-login-password") echo password ;;
  "ecr describe-images")
    repository=$(arg --repository-name "$@") tag=$(arg --image-ids "$@")
    cat "$T/ecr/${repository##*/}:${tag#imageTag=}" 2> /dev/null || { echo "ImageNotFoundException" >&2; exit 254; } ;;
  "ecs register-task-definition") arg --cli-input-json "$@" | jq -r '.containerDefinitions[0].image' > "$T/setup-image"; echo arn:db-setup:1 ;;
  "ecs run-task") echo "databases" >> "$T/log"; echo '{"tasks":[{"taskArn":"arn:task/c/setup1"}]}' ;;
  "ecs describe-tasks")
    if [[ "$*" == *setup1* ]]; then
      code=$(head -1 "$T/setup-codes"); sed -i 1d "$T/setup-codes"
      echo '{"tasks":[{"lastStatus":"STOPPED","stoppedReason":"Essential container in task exited","containers":[{"exitCode":'"$code"'}]}]}'
    else
      echo '{"tasks":[{"taskArn":"arn:task/c/old1","taskDefinitionArn":"api:1","stoppedAt":"2026-01-02","stoppedReason":"Scaling","containers":[{}]},{"taskArn":"arn:task/c/new1","taskDefinitionArn":"api:2","stoppedAt":"2026-01-01","stoppedReason":"Task failed container health checks","containers":[{"name":"metrics","exitCode":0},{"name":"api","exitCode":1}]}]}'
    fi ;;
  "ecs describe-services") cat "$T/services.json" ;;
  "ecs list-tasks") echo '["arn:task/c/old1","arn:task/c/new1"]' ;;
  "logs get-log-events") echo '["output of '"$(arg --log-stream-name "$@")"'"]' ;;
  *) echo "unexpected: aws $*" >&2; exit 1 ;;
esac
STUB
cat > "$T/bin/docker" <<'STUB'
#!/bin/bash
digest() { echo "sha256:$(sed 's/.*\///; s/[:@].*//' <<< "$1" | sha256sum | cut -c 1-64)"; }
case "$*" in
  login*) cat > /dev/null ;;
  "buildx imagetools inspect"*) [[ "$4" != *"/$(cat "$T/missing"):"* ]] || exit 1; echo "{\"digest\":\"$(digest "$4")\"}" ;;
  "buildx imagetools create"*) echo "copy" >> "$T/log"; digest "$6" > "$T/ecr/${5##*/}" ;;
  *) echo "unexpected: docker $*" >&2; exit 1 ;;
esac
STUB
cat > "$T/bin/terraform" <<'STUB'
#!/bin/bash
shift # -chdir
case "$1" in
  init) ;;
  plan) echo "lock $*" | grep -o 'lock=[a-z]*' > "$T/lock"; touch "$(sed -n 's/.*-out=\([^ ]*\).*/\1/p' <<< "$*")" ;;
  show) cat "$T/plan.json" ;;
  apply) echo "services" >> "$T/log"; echo "aws_ecs_service.this: 123456789012" ;;
  output) echo '{"api":"api:2","click-router":"click-router:2"}' ;;
esac
STUB
printf '#!/bin/bash\nprintf 200\n' > "$T/bin/curl"
chmod +x "$T/bin/"*
export PATH="$T/bin:$PATH" RELEASE_POLL_SECONDS=0
unset GITHUB_ACTIONS GITHUB_OUTPUT

# ── A repository with one commit on main and one that isn't ──────────────
cp "$scripts/release.sh" "$T/repo/infra/aws/scripts/"
printf '#!/bin/bash\necho "site $1" >> "$T/log"\n' > "$T/repo/infra/aws/scripts/publish-site.sh"
chmod +x "$T/repo/infra/aws/scripts/publish-site.sh"
mkdir -p "$T/repo/infra/aws/terraform"
touch "$T/repo/infra/aws/terraform/x" "$T/repo/workers/notification-templates/x"
git() { command git -C "$T/repo" -c user.name=test -c user.email=test@example.com -c commit.gpgsign=false "$@"; }
git init -q
git add -A
git commit -qm "On main"
main=$(git rev-parse HEAD)
git update-ref refs/remotes/origin/main HEAD
git commit -q --allow-empty -m "Not on main"
branch=$(git rev-parse HEAD)

cat > "$T/platform.json" <<'JSON'
{"cluster_arn": "arn:cluster/c", "domain": "example.com", "publish_dns": true, "router_addresses": ["192.0.2.1"], "templates_bucket": "templates",
 "repositories": {"api": "r/api", "click-router": "r/click-router", "db-setup": "r/db-setup", "safe-browsing": "r/safe-browsing", "cloudwatch-agent": "r/cloudwatch-agent"},
 "sites": {"dashboard": {"bucket": "b", "distribution": "d"}},
 "db_setup": {"subnets": ["s"], "security_group": "g", "log_group": "/shortas/dev/db-setup", "task": {"family": "f", "containerDefinitions": [{"image": "r/db-setup"}]}}}
JSON
container() { jq -nc --arg image "$1" --arg level "$2" --argjson more "${3:-{\}}" '[{image: $image, environment: [{name: "LEVEL", value: $level}, {name: "KEPT", value: "x"}], portMappings: [{containerPort: 80, protocol: "tcp"}]} + $more] | tojson'; }
# What AWS returns has its defaults filled in.
aws_defaults='{"portMappings": [{"containerPort": 80, "hostPort": 80, "protocol": "tcp"}], "systemControls": [], "volumesFrom": []}'
plan() {
  jq -n --argjson old "$(container r/api:1 info "$aws_defaults")" --argjson new "$(container r/api:2 "$1")" --argjson tasks "$2" '{resource_changes: [
    {address: "module.services.module.service[\"api\"].aws_ecs_task_definition.this", type: "aws_ecs_task_definition",
     change: {actions: ["create", "delete"], before: {cpu: "256", container_definitions: $old}, after: {cpu: "512", container_definitions: $new}}},
    {address: "module.services.module.service[\"api\"].aws_ecs_service.this", type: "aws_ecs_service", change: {actions: ["update"], before: {}, after: {desired_count: $tasks}}},
    {address: "module.services.same", type: "x", change: {actions: ["no-op"], before: {}, after: {}}}]}' > "$T/plan.json"
}
services() { # api's task definition and state
  jq -n --arg definition "$1" --arg state "$2" '{services: [
    {serviceName: "api", deployments: [{status: "PRIMARY", taskDefinition: $definition, rolloutState: $state}, {status: "ACTIVE", taskDefinition: "api:0", rolloutState: "COMPLETED"}]},
    {serviceName: "click-router", deployments: [{status: "PRIMARY", taskDefinition: "click-router:2", rolloutState: "COMPLETED"}]}]}' > "$T/services.json"
}

reset() {
  rm -rf "$T/ecr"; mkdir "$T/ecr"; : > "$T/log"; echo none > "$T/missing"; echo 0 > "$T/setup-codes"
  plan info 1; services api:2 COMPLETED
}
run() { code=0; out=$("$T/repo/infra/aws/scripts/release.sh" "$@" 2>&1 < /dev/null) || code=$?; }
id() { run "$@" --plan; sed -n 's/^ID of these changes: //p' <<< "$out"; }
failures=0
ok() { # name, then a command that must succeed
  local name="$1"; shift
  if "$@"; then echo "ok    $name"; else echo "FAIL  $name"; failures=$((failures + 1)); sed 's/^/      | /' <<< "exit $code"$'\n'"$out"; fi
}
has() { grep -qF -- "$1" <<< "$out"; }
hasnt() { ! has "$1"; }
log_is() { [ "$(tr '\n' ' ' < "$T/log" | sed 's/@[^ ]*//g; s/ $//')" = "$1" ]; }

# ── Tests ────────────────────────────────────────────────────────────────
reset
run dev "$branch" --plan
ok "a plan changes nothing" log_is ""
ok "a plan takes no lock" grep -qx lock=false "$T/lock"
ok "a plan names what changes" has 'module.service["api"].aws_ecs_task_definition.this: image; cpu 256 → 512'
ok "a plan leaves out what stays" hasnt "module.services.same"
ok "a plan leaves out AWS's defaults" hasnt "container "
plan secret-looking 1
run dev "$branch" --plan
ok "a plan names changed settings without their values" has "settings LEVEL"
ok "a plan hides values" hasnt "secret-looking"

reset
approved=$(id dev "$branch")
run dev "$branch" --approved "$approved"
ok "a release succeeds" [ "$code" = 0 ]
ok "databases come before services, sites last" log_is "copy copy copy copy copy databases services templates site ghcr.io/shortas-tech/shortas/dashboard"
ok "the database setup is this commit's" grep -qx "r/db-setup:$branch" "$T/setup-image"
: > "$T/log"; echo 0 > "$T/setup-codes"
run dev "$branch" --approved "$approved"
ok "a repeated release copies no images" log_is "databases services templates site ghcr.io/shortas-tech/shortas/dashboard"

ok "a platform without the guide isn't asked for it" hasnt "https://docs."
cp "$T/platform.json" "$T/platform-old.json"
jq '.sites.docs = {bucket: "b2", distribution: "d2"}' "$T/platform-old.json" > "$T/platform.json"
: > "$T/log"; echo 0 > "$T/setup-codes"
run dev "$branch" --approved "$approved"
ok "the guide is released and checked" has "https://docs.example.com/: 200"
ok "with the other sites" log_is "databases services templates site ghcr.io/shortas-tech/shortas/dashboard site ghcr.io/shortas-tech/shortas/docs"
mv "$T/platform-old.json" "$T/platform.json"

plan info 7
ok "scaling in between keeps the approval" [ "$(id dev "$branch")" = "$approved" ]
plan debug 1; : > "$T/log"
run dev "$branch" --approved "$approved"
ok "other changes than approved are refused" has "no longer the approved ones"
ok "and nothing was changed" log_is ""
run dev "$branch"
ok "without a terminal it asks nobody and stops" log_is ""

reset; echo dashboard > "$T/missing"
run dev "$branch" --approved "$approved"
ok "a missing image stops it" has "Not published for this commit: dashboard"
ok "before any change" log_is ""

reset; echo sha256:other > "$T/ecr/api:$branch"
run dev "$branch" --approved "$approved"
ok "another image under the same tag stops it" has "api in AWS isn't the published image"

reset; echo 1 > "$T/setup-codes"
run dev "$branch" --approved "$approved"
ok "a broken migration fails the release" [ "$code" != 0 ]
ok "and leaves the services alone" log_is "copy copy copy copy copy databases"
ok "and shows its output" has "output of task/db-setup/setup1"

reset; printf '3\n0\n' > "$T/setup-codes"
run dev "$branch" --approved "$approved"
ok "new tables get their rights after the services" log_is "copy copy copy copy copy databases services databases templates site ghcr.io/shortas-tech/shortas/dashboard"

for state in "api:1 COMPLETED" "api:2 FAILED"; do
  reset; read -r definition rollout <<< "$state"; services "$definition" "$rollout"
  run dev "$branch" --approved "$approved"
  ok "$state: a version that isn't healthy fails the release" has "previous version of api,"
  ok "$state: it says why" has "Task failed container health checks (exit code 1)"
  ok "$state: it shows the new version's output" has "output of task/api/new1"
  ok "$state: sites stay" log_is "copy copy copy copy copy databases services"
done
export GITHUB_ACTIONS=true
run dev "$branch" --approved "$approved"
ok "public logs hide services' output" hasnt "output of task"
ok "and Terraform's" hasnt "aws_ecs_service.this: 123456789012"
unset GITHUB_ACTIONS

reset
run prod "$branch" --plan
ok "prod refuses a commit that isn't on main" has "is not on origin/main"
run prod "$main" --plan
ok "prod takes one that is" [ "$code" = 0 ]
run staging "$main"
ok "unknown environments are refused" [ "$code" = 2 ]
run dev nothing --plan
ok "unknown commits are refused" has "There is no commit nothing here"

echo
[ "$failures" = 0 ] && echo "all passed" || { echo "$failures failed"; exit 1; }
