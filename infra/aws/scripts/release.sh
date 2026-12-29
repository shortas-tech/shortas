#!/bin/bash
# Releases one commit to an AWS environment: images, databases, services,
# notification templates and sites. Releasing the same commit again changes
# nothing, and releasing an earlier one goes back to it.
#
#   release.sh <dev|prod> <commit>                   shows the changes and asks
#   release.sh <dev|prod> <commit> --plan            only shows them
#   release.sh <dev|prod> <commit> --approved <id>   doesn't ask, but stops if
#                                                    the changes aren't those
#                                                    that --plan gave this ID
#
# Needs git, docker, jq, terraform and the AWS CLI, signed in to the right
# account. The commit must be on GitHub, with its images published. Terraform
# and templates are taken from the commit too, not from your working copy.
set -euo pipefail

usage() { sed -n '2,/^set -euo/{/^set/d;s/^# \{0,1\}//p}' "$0" >&2; exit 2; }
fail() { echo "✗ $*" >&2; exit 1; }
step() { printf '\n== %s\n' "$*"; }

[ $# -ge 2 ] || usage
environment="$1" mode="${3:-ask}" approved="${4:-}"
case "$environment" in dev | prod) ;; *) usage ;; esac
case "$mode" in
  ask | --plan) ;;
  --approved) [ -n "$approved" ] || usage ;;
  *) usage ;;
esac

export AWS_REGION=us-east-1 AWS_PAGER="" TF_IN_AUTOMATION=1 TF_INPUT=0
scripts=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
registry="${RELEASE_REGISTRY:-ghcr.io/shortas-tech/shortas}"
# Not ours, in fixed versions. Their tags are the ones in environments/*/services:
# raise both to change the version, because tags can't be moved.
declare -A others=(
  [safe-browsing:1]="docker.io/mlsecproject/gglsbl-rest@sha256:13a4d9edc41b07f589562b2dc4d58afb8ff8531b84cf090610335828dc5314c0"
  [cloudwatch-agent:1]="public.ecr.aws/cloudwatch-agent/cloudwatch-agent@sha256:c725bf8dbe54a1d55461b210eab163899aebb8eb7138f6b5e062afe2b512cf85" # 1.300076.0
)
poll="${RELEASE_POLL_SECONDS:-10}"
# This repository is public, and so are its workflows' logs: there, services'
# own output isn't shown.
public="${GITHUB_ACTIONS:-false}"

cd "$scripts"
commit=$(git rev-parse --verify --quiet --end-of-options "$2^{commit}") || fail "There is no commit $2 here. Run git fetch first."
if [ "$environment" = prod ] && ! git merge-base --is-ancestor "$commit" origin/main; then
  fail "$commit is not on origin/main. prod only gets commits that are."
fi

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
git -C "$(git rev-parse --show-toplevel)" archive "$commit" infra/aws/terraform workers/notification-templates | tar -x -C "$work"
root="$work/infra/aws/terraform/environments/$environment/services"

account=$(aws sts get-caller-identity --query Account --output text)
[ "$public" = false ] || echo "::add-mask::$account"
state_bucket="shortas-terraform-state-$account"
aws s3 cp --only-show-errors "s3://$state_bucket/$environment/platform.json" "$work/platform.json" \
  || fail "This account has no platform for $environment, or it is older than this script: apply environments/$environment/platform."
platform() { jq -er "$@" "$work/platform.json"; }

echo "Release $commit to $environment"
echo "  $(git log -1 --format='%s (%ad)' --date=short "$commit")"

# ── Images ───────────────────────────────────────────────────────────────

digest_of() { docker buildx imagetools inspect "$1" --format '{{json .Manifest}}' 2> /dev/null | jq -er .digest; }

step "Published images"
others_tagged=("${!others[@]}")
mapfile -t images < <(jq -r '.repositories | keys - $ARGS.positional | .[]' "$work/platform.json" --args "${others_tagged[@]%:*}")
mapfile -t sites < <(platform '.sites | keys[]')
[ ${#images[@]} -gt 0 ] && [ ${#sites[@]} -gt 0 ] || fail "platform.json names no images or sites."
declare -A digests
missing=()
for name in "${images[@]}" "${sites[@]}"; do
  digests[$name]=$(digest_of "$registry/$name:$commit") || missing+=("$name")
done
[ ${#missing[@]} = 0 ] || fail "Not published for this commit: ${missing[*]}. Nothing was changed. See \"Build and publish images\" on GitHub."
echo "all ${#digests[@]} are there"

# ── Plan ─────────────────────────────────────────────────────────────────

# Terraform's own output names addresses and settings, so it is kept from
# public logs. Errors are always shown.
tf() {
  if [ "$public" = false ]; then terraform -chdir="$root" "$@"
  else terraform -chdir="$root" "$@" > /dev/null; fi
}

step "Changes to services"
terraform -chdir="$root" init -no-color -backend-config="bucket=$state_bucket" > "$work/init.log" || { cat "$work/init.log" >&2; exit 1; }
lock=true
[ "$mode" != --plan ] || lock=false # the role that plans on GitHub can't write
terraform -chdir="$root" plan -no-color -lock="$lock" -out="$work/tfplan" \
  -var "state_bucket=$state_bucket" -var "image_tag=$commit" > "$work/plan.log" || { cat "$work/plan.log" >&2; exit 1; }
terraform -chdir="$root" show -json "$work/tfplan" > "$work/plan.json"

jq -r '
  # AWS adds empty settings and the host port, which are no changes.
  def plain: with_entries(select(.value != null and .value != []))
    | if .portMappings then .portMappings |= map({containerPort, protocol}) else . end;
  def containers: .container_definitions // "[]" | fromjson | map(plain);
  def container: containers[0] // {};
  def pairs($list): [$list // [] | .[] | {key: .name, value: (.value // .valueFrom)}] | from_entries;
  def different($a; $b): [($a + $b | keys[]) | select($a[.] != $b[.])];
  [.resource_changes[]? | select(.change.actions | . != ["no-op"] and . != ["read"])]
  | if length == 0 then "none" else .[] |
      (.address | sub("^module\\.services\\."; "")) as $name | .change as $c
      | ($c.actions | if length == 2 then "replace" else .[0] end) as $action
      | if .type == "aws_ecs_task_definition" and $action == "replace" then
          ($c.before | container) as $old | ($c.after | container) as $new
          | [ (if $old.image != $new.image then "image" else empty end),
              (["cpu", "memory"][] | select($c.before[.] != $c.after[.]) | "\(.) \($c.before[.]) → \($c.after[.])"),
              (different(pairs($old.environment); pairs($new.environment)) | select(length > 0) | "settings " + join(", ")),
              (different(pairs($old.secrets); pairs($new.secrets)) | select(length > 0) | "secrets " + join(", ")),
              (different($old | del(.image, .environment, .secrets); $new | del(.image, .environment, .secrets)) | select(length > 0) | "container " + join(", ")),
              (if ($c.before | containers[1:]) != ($c.after | containers[1:]) then "metrics container" else empty end)
            ] | "replace  \($name): " + join("; ")
        else "\($action + "       " | .[0:7])  \($name)" end
    end' "$work/plan.json"
# The same changes always have the same ID. Scaling may change the number of
# tasks in between, which a release doesn't set.
id=$(jq -cS '[.resource_changes[]? | select(.change.actions | . != ["no-op"] and . != ["read"])
  | {address, actions: .change.actions, after: (.change.after | if type == "object" then del(.desired_count) else . end)}] | sort_by(.address)' \
  "$work/plan.json" | cat - <(echo "$environment $commit") | sha256sum | cut -d ' ' -f 1)

case "$mode" in
  --plan)
    printf '\nID of these changes: %s\n' "$id"
    [ -z "${GITHUB_OUTPUT:-}" ] || printf 'commit=%s\nid=%s\n' "$commit" "$id" >> "$GITHUB_OUTPUT"
    exit 0
    ;;
  --approved) [ "$approved" = "$id" ] || fail "The changes are no longer the approved ones. Nothing was changed: start again." ;;
  ask)
    [ -t 0 ] || fail "Nobody to ask: use --plan and --approved."
    printf '\nDatabase changes, notification templates and the sites come with it.\nFull plan: terraform show %s\n' "$work/tfplan"
    read -rp "Type $environment to release: " answer
    [ "$answer" = "$environment" ] || fail "Not released."
    ;;
esac

# ── Copy images ──────────────────────────────────────────────────────────

step "Copy images"
aws ecr get-login-password | docker login --username AWS --password-stdin "$account.dkr.ecr.$AWS_REGION.amazonaws.com" > /dev/null 2>&1 \
  || fail "Can't sign in to the registry."
# The digest behind a tag, or nothing. Tags can't be moved.
present() {
  local out
  if out=$(aws ecr describe-images --repository-name "shortas/$environment/$1" --image-ids "imageTag=$2" \
    --query 'imageDetails[0].imageDigest' --output text 2>&1); then echo "$out"
  elif [[ "$out" != *ImageNotFound* ]]; then echo "$out" >&2; return 1; fi
}
copied=0
for name in "${images[@]}"; do
  repository=$(platform --arg name "$name" '.repositories[$name]')
  digest=$(present "$name" "$commit")
  if [ -z "$digest" ]; then
    docker buildx imagetools create -t "$repository:$commit" "$registry/$name@${digests[$name]}" > /dev/null 2> "$work/copy.log" \
      || { cat "$work/copy.log" >&2; fail "Can't copy $name."; }
    digest=$(present "$name" "$commit")
    copied=$((copied + 1))
  fi
  [ "$digest" = "${digests[$name]}" ] || fail "$name in AWS isn't the published image."
done
for other in "${others_tagged[@]}"; do
  name="${other%:*}" tag="${other#*:}"
  digest=$(present "$name" "$tag")
  if [ -z "$digest" ]; then
    docker buildx imagetools create -t "$(platform --arg name "$name" '.repositories[$name]'):$tag" "${others[$other]}" > /dev/null 2> "$work/copy.log" \
      || { cat "$work/copy.log" >&2; fail "Can't copy $name."; }
    copied=$((copied + 1))
  fi
done
echo "$copied copied, the others were there"

# ── Databases ────────────────────────────────────────────────────────────

cluster=$(platform .cluster_arn)

# The last lines a task wrote.
logs() {
  local group="$1" stream="$2"
  if [ "$public" = false ]; then
    aws logs get-log-events --log-group-name "$group" --log-stream-name "$stream" --limit 25 \
      --query 'events[].message' --output json 2> /dev/null | jq -r '.[]' | sed 's/^/    /' || true
  else
    echo "    Its output isn't shown in public logs: aws logs tail $group --log-stream-names $stream"
  fi
}

# Runs the setup and sets `pending` when it must run again after the services.
prepare_databases() {
  local task_definition task reply code
  task_definition=$(aws ecs register-task-definition --query taskDefinition.taskDefinitionArn --output text \
    --cli-input-json "$(platform -c --arg tag "$commit" '.db_setup.task | .containerDefinitions[0].image += ":" + $tag')")
  reply=$(aws ecs run-task --cluster "$cluster" --task-definition "$task_definition" --launch-type FARGATE --output json \
    --network-configuration "$(platform -c '.db_setup | {awsvpcConfiguration: {subnets, securityGroups: [.security_group], assignPublicIp: "DISABLED"}}')")
  task=$(jq -er '.tasks[0].taskArn' <<< "$reply") || fail "The database setup didn't start: $(jq -c .failures <<< "$reply")"
  for ((i = 0; i < 360; i++)); do
    reply=$(aws ecs describe-tasks --cluster "$cluster" --tasks "$task" --output json)
    [ "$(jq -r '.tasks[0].lastStatus' <<< "$reply")" != STOPPED ] || break
    sleep "$poll"
  done
  code=$(jq -r '.tasks[0].containers[0].exitCode // "none"' <<< "$reply")
  pending=false
  case "$code" in
    0) echo "done" ;;
    3) echo "done, except rights on tables that the Management API still has to create"; pending=true ;;
    *)
      jq -r '.tasks[0] | "  \(.stoppedReason // "still running after an hour") \(.containers[0].reason // "")"' <<< "$reply" >&2
      logs "$(platform .db_setup.log_group)" "task/db-setup/${task##*/}" >&2
      fail "The databases couldn't be prepared. Services weren't changed."
      ;;
  esac
}

step "Prepare the databases"
prepare_databases

# ── Services ─────────────────────────────────────────────────────────────

step "Update services"
tf apply -no-color "$work/tfplan"
terraform -chdir="$root" output -json task_definitions > "$work/expected.json"

# One line per service: name, and done, waiting or failed. ECS puts back the
# previous version of a service that doesn't become healthy, so a service that
# is stable isn't enough: it must run what this release gave it.
states() {
  local names
  while mapfile -t -n 10 names && [ ${#names[@]} -gt 0 ]; do
    aws ecs describe-services --cluster "$cluster" --services "${names[@]}" --output json
  done < <(jq -r 'keys[]' "$work/expected.json") | jq -rs --slurpfile expected "$work/expected.json" '
    ([.[].services[]] | map({key: .serviceName, value: .}) | from_entries) as $services
    | $expected[0] | to_entries[]
    | (($services[.key].deployments // []) | map(select(.status == "PRIMARY"))[0]) as $now
    | "\(.key) " + (
        if $now == null or $now.taskDefinition != .value or $now.rolloutState == "FAILED" then "failed"
        elif $now.rolloutState == "COMPLETED" then "done" else "waiting" end)'
}

last=""
for ((i = 0; i < 180; i++)); do
  states > "$work/states"
  waiting=$(awk '$2 == "waiting" { printf " %s", $1 }' "$work/states")
  [ -n "$waiting" ] || break
  [ "$waiting" = "$last" ] || echo "waiting for:$waiting"
  last="$waiting"
  sleep "$poll"
done
failed=$(awk '$2 != "done" { print $1 }' "$work/states")
if [ -n "$failed" ]; then
  for name in $failed; do
    echo "✗ $name" >&2
    mapfile -t stopped < <(aws ecs list-tasks --cluster "$cluster" --service-name "$name" --desired-status STOPPED --query taskArns --output json | jq -r '.[]')
    [ ${#stopped[@]} -gt 0 ] || continue
    aws ecs describe-tasks --cluster "$cluster" --tasks "${stopped[@]:0:100}" --output json \
      | jq -c --arg new "$(jq -r --arg name "$name" '.[$name]' "$work/expected.json")" '[.tasks[] | select(.taskDefinitionArn == $new)] | sort_by(.stoppedAt) | last // empty' > "$work/stopped.json"
    [ -s "$work/stopped.json" ] || continue
    jq -r --arg name "$name" '"  \(.stoppedReason // "")" + ((.containers | map(select(.name == $name))[0] // {}) | (if .exitCode then " (exit code \(.exitCode))" else "" end) + (if .reason then " \(.reason)" else "" end))' "$work/stopped.json" >&2
    logs "/shortas/$environment/$name" "task/$name/$(jq -r '.taskArn | split("/") | last' "$work/stopped.json")" >&2
  done
  fail "ECS went back to the previous version of ${failed//$'\n'/, }, because the new one didn't become healthy.
  The other services run the new one. Release a corrected commit, or the previous one. The sites weren't changed."
fi
echo "all $(wc -l < "$work/states") run this version"

if [ "$pending" = true ]; then
  step "Give access to the new tables"
  prepare_databases
  [ "$pending" = false ] || fail "The Management API still hasn't created its tables."
fi

# ── Templates and sites ──────────────────────────────────────────────────
# Last, because a new dashboard may need the new API.

step "Notification templates"
templates="s3://$(platform .templates_bucket)/notification-templates"
aws s3 cp "$work/workers/notification-templates" "$templates" --recursive --only-show-errors
aws s3 sync "$work/workers/notification-templates" "$templates" --delete --size-only --only-show-errors
echo "copied"

for name in "${sites[@]}"; do
  step "Site: $name"
  "$scripts/publish-site.sh" "$registry/$name@${digests[$name]}" "$(platform --arg name "$name" '.sites[$name].bucket')" "$(platform --arg name "$name" '.sites[$name].distribution')"
done

# ── Check ────────────────────────────────────────────────────────────────

step "Public addresses"
domain=$(platform .domain)
broken=0
check() {
  local url="$1" want="$2" got=""
  for ((i = 0; i < 6; i++)); do
    got=$(curl -s -o /dev/null -m 15 -w '%{http_code}' "$url") || true
    if [[ "$got" =~ ^($want)$ ]]; then echo "$url: $got"; return; fi
    sleep "$poll"
  done
  echo "✗ $url: ${got:-no answer}" >&2
  broken=1
}
if [ "$(jq -r .publish_dns "$work/platform.json")" = true ]; then
  check "https://$domain/" 200
  check "https://app.$domain/" 200
  check "https://admin.$domain/" 200
  check "https://api.$domain/health/live" 200
  # A platform from before the guide has no address for it.
  if jq -e '.sites | has("docs")' "$work/platform.json" > /dev/null; then check "https://docs.$domain/" 200; fi
else
  echo "$domain isn't public yet (publish_dns), so only Click Router is checked"
fi
# Any answer of Click Router will do: this name isn't a link domain.
while read -r address; do check "http://$address/" "[1-4][0-9][0-9]"; done < <(platform '.router_addresses[]')
[ "$broken" = 0 ] || fail "$commit is released, but not every address answers as it should."

printf '\n✓ %s runs %s\n' "$environment" "$commit"
