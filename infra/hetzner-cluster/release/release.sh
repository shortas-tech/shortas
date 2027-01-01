#!/usr/bin/env bash
# Releases one commit of main to this cluster. Runs on a server, where install.sh
# puts it. Releasing an earlier commit goes back to it.
#
#   release.sh <commit>                   shows the changes and asks
#   release.sh <commit> --plan            only shows them
#   release.sh <commit> --approved <id> [<lines>]
#                                         doesn't ask, but stops if the changes
#                                         aren't those that --plan gave this ID.
#                                         If that release has started already, it
#                                         is followed, after its first <lines>
#   release.sh --status                   the last release, or the running one
#
# A release goes on when the connection breaks. Its output is kept in the cluster,
# so every server can show it. It names no secrets and no servers, because GitHub
# shows it to everyone. The rest is in the log folder of the server.
#
# Settings are in /etc/shortas/release.conf, see install.sh.
# Needs git, jq, curl, helm and kubectl.
set -euo pipefail

usage() { sed -n '2,/^set -euo/{/^set/d;s/^# \{0,1\}//p}' "$0" >&2; exit 2; }

# shellcheck disable=SC1090
. "${RELEASE_CONFIG:-/etc/shortas/release.conf}"
: "${ENVIRONMENT:?}" "${REPOSITORY:?}" "${LOGS:?}" "${KUBECONFIG:?}"
export KUBECONFIG
namespace=shortas timeout="${TIMEOUT:-10m}" beat="${BEAT_SECONDS:-5}" poll="${POLL_SECONDS:-2}"
# Where helm and kubectl may write.
export HOME="${LOGS}/home"

umask 077
mkdir -p "$HOME"
find "$LOGS" -maxdepth 1 -name '*.log' -mtime +30 -delete

# Programs may name servers in their errors, so those go to a file. Only what is
# written on purpose is shown.
work="" log="$LOGS/$(date -u +%Y%m%dT%H%M%S)-$$.log"
exec 3>&2 2>> "$log"
fail() { printf '✗ %s\n' "$*" >&3; exit 1; }
step() { printf '\n== %s\n' "$*"; }
k() { kubectl --namespace "$namespace" "$@"; }
h() { helm --namespace "$namespace" "$@"; }
trap 'code=$?; [ -z "$work" ] || rm -rf "$work"; [ "$code" = 0 ] || [ "$code" = 1 ] || echo "✗ Stopped unexpectedly. See $(basename "$log") on the server." >&3; [ -s "$log" ] || rm -f "$log"' EXIT

# ── The record of the last release ───────────────────────────────────────
# A ConfigMap, so that all servers see the same: one release at a time, its
# output and its result. `beat` rises while a server works on it.

read_record() {
  local all
  all=$(k get configmaps --field-selector metadata.name=release --output json) || return 1
  jq -c '.items[0] // {}' <<< "$all"
}
of() { jq -r --arg key "$1" '.data[$key] // ""' <<< "$record"; }

# Takes the record for a release, and fails if somebody else changed it since it
# was read. Nobody can start a second release that way.
take_record() {
  local seen
  if [ "$(of state)" = running ]; then
    seen=$(of beat)
    for _ in 1 2 3 4 5 6; do
      sleep "$beat"
      record=$(read_record) || fail "The cluster doesn't answer."
      [ "$(of state)" = running ] && [ "$(of beat)" = "$seen" ] || fail "Another release is running: $(of commit). Nothing was changed."
    done
    echo "The last release stopped with its server. This one starts from what it left." >&3
  fi
  local new
  new=$(jq -c --arg commit "$commit" --arg id "$id" --arg number "$(($(of number) + 1))" '{
    apiVersion: "v1", kind: "ConfigMap",
    metadata: ({name: "release"} + (if .metadata then {resourceVersion: .metadata.resourceVersion} else {} end)),
    data: {commit: $commit, id: $id, number: $number, state: "running", beat: "0", output: ""}}' <<< "$record")
  if [ "$record" = "{}" ]; then k create --filename - <<< "$new" > /dev/null
  else k replace --filename - <<< "$new" > /dev/null; fi || fail "Another release has just started. Nothing was changed."
}

# Shows the output of a release from line $2 on, until it ends.
follow() {
  local id="$1" shown="${2:-0}" last="" quiet=0 now state
  while :; do
    if now=$(read_record); then
      record="$now"
      [ "$(of id)" = "$id" ] || fail "A later release has started: $(of commit)."
      state=$(of state)
      jq -j '.data.output // ""' <<< "$record" | tail -n "+$((shown + 1))" > "$work/new"
      cat "$work/new"
      shown=$((shown + $(wc -l < "$work/new")))
      case "$state" in
        succeeded) return 0 ;;
        failed) return 1 ;;
      esac
      now="$(of beat)"
    fi
    if [ "$now" = "$last" ]; then quiet=$((quiet + 1)); else quiet=0 last="$now"; fi
    [ "$quiet" -lt 45 ] || fail "The server that worked on this release doesn't any more. The services may be half changed: start a release again, which first goes back."
    sleep "$poll"
  done
}

# ── What would change ────────────────────────────────────────────────────

# The last revision that worked. A newer one may have failed or been cut off.
base_revision() {
  local history
  if ! history=$(h history services --max 20 --output json 2> "$work/history"); then
    grep -q 'not found' "$work/history" && return 0
    cat "$work/history" >&2
    return 1
  fi
  jq -r '(map(select(.status == "deployed"))[-1] // map(select(.status == "superseded"))[-1] // {}).revision // ""' <<< "$history"
}

# Objects as one list in JSON, without needing another program to read YAML.
objects() { kubectl --namespace "$namespace" create --dry-run=client --validate=false --output json --filename "$1" | jq -s 'map(if .kind == "List" then .items[] else . end)'; }

# 0: published, 1: not published, 2: the registry doesn't answer
published() {
  local image="$1" scheme="${REGISTRY_SCHEME:-https}" host path answer code challenge token
  host="${image%%/*}" path="${image#*/}"
  local get=(curl -sS -m 20 --retry 2 -o /dev/null -D - --head
    -H 'Accept: application/vnd.oci.image.index.v1+json, application/vnd.docker.distribution.manifest.list.v2+json, application/vnd.oci.image.manifest.v1+json, application/vnd.docker.distribution.manifest.v2+json'
    "$scheme://$host/v2/${path%:*}/manifests/${path##*:}")
  answer=$("${get[@]}" | tr -d '\r') || return 2
  code=$(awk '/^HTTP/ { code = $2 } END { print code }' <<< "$answer")
  if [ "$code" = 401 ]; then
    challenge=$(grep -i '^www-authenticate: bearer' <<< "$answer") || return 2
    part() { sed -n "s/.*[ ,]$1=\"\([^\"]*\)\".*/\1/p" <<< "$challenge"; }
    # The login only goes to the registry itself.
    local login=()
    if [ -s "${REGISTRY_LOGIN:-}" ] && [[ "$(part realm)" == "$scheme://$host/"* ]]; then login=(--config "$REGISTRY_LOGIN"); fi
    token=$(curl "${login[@]}" -sS -m 20 --retry 2 -G "$(part realm)" --data-urlencode "service=$(part service)" --data-urlencode "scope=$(part scope)") || return 2
    token=$(jq -r '.token // .access_token // ""' <<< "$token") || return 2
    [ -n "$token" ] || return 1
    answer=$("${get[@]}" -H "Authorization: Bearer $token" | tr -d '\r') || return 2
    code=$(awk '/^HTTP/ { code = $2 } END { print code }' <<< "$answer")
  fi
  case "$code" in 200) ;; 401 | 403 | 404) return 1 ;; *) return 2 ;; esac
}

check_images() {
  local image jobs=() i code missing=() silent=0
  mapfile -t images < <(jq -r '[.. | objects | .image? | strings] | unique[]' "$work/new.json" | grep -F ":$commit")
  for image in "${images[@]}"; do published "$image" & jobs+=($!); done
  for i in "${!images[@]}"; do
    code=0
    wait "${jobs[$i]}" || code=$?
    case "$code" in 0) ;; 1) image="${images[$i]##*/}"; missing+=("${image%:*}") ;; *) silent=1 ;; esac
  done
  [ ${#missing[@]} = 0 ] || fail "Not published for this commit, or the login for the registry isn't valid any more: ${missing[*]}. Nothing was changed. See \"Build and publish images\" on GitHub."
  if [ "$silent" = 1 ]; then
    local ran=0 number
    for number in $(h history services --output json | jq -r '.[] | select(.status | IN("deployed", "superseded")) | .revision'); do
      [ "$(h get values services --revision "$number" --output json | jq -r .image.tag)" != "$commit" ] || ran=1
    done
    [ "$ran" = 1 ] || fail "The registry doesn't answer, and this commit hasn't run here before. Nothing was changed."
    echo "The registry doesn't answer. This commit has run here before, so its images are probably still on the servers."
  else
    echo "all ${#images[@]} are there"
  fi
}

# Every secret that the services read, with a value.
check_secrets() {
  local missing
  k get secrets --output json | jq '[.items[] | .metadata.name as $name | .data // {} | to_entries[] | select(.value != "" or .key == "administrators") | "\($name): \(.key)"]' > "$work/secrets.json"
  missing=$(jq -r --slurpfile present "$work/secrets.json" '
    [(.. | objects | .secretKeyRef? | objects | select(.optional != true) | "\(.name): \(.key)")] | unique - $present[0] | join(", ")' "$work/new.json")
  [ -z "$missing" ] || fail "Missing in the cluster: $missing. Nothing was changed. See secrets.sh."
}

changes() {
  jq -n -r --slurpfile old "$work/old.json" --slurpfile new "$work/new.json" '
    def tidy: del(.metadata.labels["helm.sh/chart"]?, .metadata.namespace?);
    def index: map(select(.metadata.annotations["helm.sh/hook"]? == null) | tidy | {key: "\(.kind)/\(.metadata.name)", value: .}) | from_entries;
    def container: .spec.template.spec.containers[0];
    def pairs: [.env // [] | .[] | {key: .name, value: (.value // .valueFrom)}] | from_entries;
    def different($a; $b): [($a + $b | keys[]) | select($a[.] != $b[.])];
    ($old[0] | index) as $old | ($new[0] | index) as $new
    | [($old + $new | keys[]) as $name | $old[$name] as $a | $new[$name] as $b | select($a != $b)
      | if $a == null then "new      \($name)"
        elif $b == null then "remove   \($name)"
        elif $b.kind == "Deployment" then
          ($a | container) as $from | ($b | container) as $to
          | [ (if $a.spec.replicas != $b.spec.replicas then "copies \($a.spec.replicas // "by load") → \($b.spec.replicas // "by load")" else empty end),
              (if ($from.image | sub(":[^:]*$"; "")) != ($to.image | sub(":[^:]*$"; "")) then "another image" else empty end),
              (if $from.resources != $to.resources then "cpu or memory" else empty end),
              (different($from | pairs; $to | pairs) | select(length > 0) | "settings " + join(", ")),
              (if ($a | del(.spec.replicas, .spec.template.spec.containers[0]["image", "resources", "env"])) != ($b | del(.spec.replicas, .spec.template.spec.containers[0]["image", "resources", "env"])) then "how it runs" else empty end)
            ] | select(length > 0) | "change   \($name): " + join("; ")
        else "change   \($name)" end]
    | if length == 0 then "nothing but the version" else .[] end'
}

# Everything that is needed to release $1, and its ID.
prepare() {
  local base stage values
  git -C "$REPOSITORY" fetch --quiet origin '+refs/heads/main:refs/heads/main' || echo "GitHub doesn't answer, or doesn't allow this server's key. Only commits that are known here can be released."
  commit=$(git -C "$REPOSITORY" rev-parse --verify --quiet --end-of-options "$1^{commit}") || fail "There is no commit $1 on main."
  git -C "$REPOSITORY" merge-base --is-ancestor "$commit" refs/heads/main || fail "$commit is not on main. Nothing was changed."

  local path=infra/hetzner-cluster
  git -C "$REPOSITORY" cat-file -e "$commit:$path/environments/$ENVIRONMENT/services.yaml" || fail "This commit has no environment $ENVIRONMENT."
  git -C "$REPOSITORY" archive "$commit" "$path/services" "$path/environments/$ENVIRONMENT" | tar -x -C "$work" --strip-components 2
  values="$work/environments/$ENVIRONMENT" stage=$(cat "$work/environments/$ENVIRONMENT/stage")
  arguments=()
  case "$stage" in
    one-server) ;;
    three-servers) arguments+=(--values "$work/services/three-servers.yaml") ;;
    *) fail "environments/$ENVIRONMENT/stage must be one-server or three-servers." ;;
  esac
  arguments+=(--values "$values/services.yaml" --set "image.tag=$commit")
  printf '%s\n' "${arguments[@]}" > "$work/arguments"
  printf '%s' "$commit" > "$work/commit"

  record=$(read_record) || fail "The cluster doesn't answer."
  base=$(base_revision) || fail "Helm can't read the releases."
  echo '[]' > "$work/old.json"
  local before=""
  if [ -n "$base" ]; then
    h get manifest services --revision "$base" > "$work/old.yaml"
    objects "$work/old.yaml" > "$work/old.json"
    before=$(h get values services --revision "$base" --output json | jq -r .image.tag)
  fi
  if ! helm template services "$work/services" --namespace "$namespace" "${arguments[@]}" > "$work/new.yaml" 2> "$work/template"; then
    cat "$work/template" >&2
    fail "The chart can't be used with these values: $(sed -n 's/.*error calling \(fail\|required\): //p' "$work/template" | head -1)"
  fi
  objects "$work/new.yaml" > "$work/new.json"

  echo "Release $commit to $ENVIRONMENT"
  echo "  $(git -C "$REPOSITORY" log -1 --format='%s (%ad)' --date=short "$commit")"
  if [ -n "$before" ]; then
    echo "It runs $before"
    if [ "$before" = "$commit" ]; then echo "  the same"
    elif git -C "$REPOSITORY" merge-base --is-ancestor "$before" "$commit"; then
      echo "  $(git -C "$REPOSITORY" rev-list --count "$before..$commit") commits are new:"
      git -C "$REPOSITORY" log --no-merges --max-count 30 --format='    %h %s' "$before..$commit"
      git -C "$REPOSITORY" diff --name-only --diff-filter=AM "$before" "$commit" -- redirect/click-aggregator-api/migrations api/migrations \
        | sed 's/^/  database change: /'
    else echo "  this goes back by $(git -C "$REPOSITORY" rev-list --count "$commit..$before") commits. Changes of databases stay"; fi
  else
    echo "Nothing was released before"
  fi

  step "Published images"
  check_images
  check_secrets
  step "Changes to services"
  changes
  id=$({ echo "$ENVIRONMENT $commit $base $(of number)"; cat "$work/old.yaml" "$work/new.yaml" 2> /dev/null; } | sha256sum | cut -d ' ' -f 1)
}

# ── The release itself, without a connection to anyone ───────────────────

save() { # state
  local patch
  patch=$(jq -Rsc --arg state "$1" --arg beat "$SECONDS" '{data: {state: $state, beat: $beat, output: .}}' < "$work/output")
  k patch configmap release --type merge --patch "$patch" > /dev/null
}

# Copies of this version that don't work, with the reason, and their logs.
troubled() {
  local pods name
  pods=$(k get pods --output json) || return 0
  jq -r --arg commit "$commit" '
    .items[] | select(.metadata.deletionTimestamp == null and .status.phase != "Succeeded")
    | select(any(.spec.containers[].image; endswith(":" + $commit)))
    | .metadata.labels.app as $app | select($app | startswith("setup-") | not)
    | (.status.containerStatuses[0] // {}) as $c
    | (if $c.ready then empty
       elif $c.state.waiting.reason // "ContainerCreating" | . != "ContainerCreating" and . != "PodInitializing" and . != "CrashLoopBackOff" then $c.state.waiting.reason
       elif $c.lastState.terminated then "stops with exit code \($c.lastState.terminated.exitCode) (\($c.lastState.terminated.reason))"
       elif $c.state.terminated then "stopped with exit code \($c.state.terminated.exitCode) (\($c.state.terminated.reason))"
       elif ([.status.conditions[]? | select(.type == "PodScheduled" and .status == "False")] | length) > 0 then "finds no server with enough room"
       elif $c.state.running and (now - ($c.state.running.startedAt | fromdate)) > 60 then "runs, but isn'\''t ready"
       else empty end) as $reason
    | "\(.metadata.name) \($app): \($reason)"' <<< "$pods" > "$work/troubled.now"
  [ -s "$work/troubled.now" ] || return 0
  cut -d ' ' -f 2- "$work/troubled.now" | sort -u > "$work/troubled"
  while read -r name _; do
    { k logs "$name" --previous --tail 40 || k logs "$name" --tail 40; } > "$work/pod.log" 2> /dev/null || continue
    [ ! -s "$work/pod.log" ] || cp "$work/pod.log" "$work/pods/$name"
  done < "$work/troubled.now"
}

waiting() {
  k get deployments --output json | jq -r --arg commit "$commit" '
    [.items[] | select(any(.spec.template.spec.containers[].image; endswith(":" + $commit)))
     | select((.status.observedGeneration // 0) < .metadata.generation or (.status.updatedReplicas // 0) < .spec.replicas or (.status.availableReplicas // 0) < .spec.replicas or (.status.replicas // 0) > .spec.replicas)
     | .metadata.name] | join(" ")'
}

# Names of migrations in a log. The rest of it isn't shown.
migrations() { grep -ohiE '(migration|version) [0-9]{3,}[a-z0-9_]*(\.sql)?( failed)?' "$@" | sort | uniq -c | sort -rn | awk '{ $1 = ""; print " " $0 }' | grep -i "${pattern:-.}" | head -3; }

run() {
  work="$1" SECONDS=0
  commit=$(cat "$work/commit")
  mapfile -t arguments < "$work/arguments"
  exec > "$work/output"
  mkdir -p "$work/pods"
  # A signal, such as a restart of the server, is a failure too.
  trap 'exit 143' TERM INT HUP
  trap 'code=$?; trap "" TERM INT HUP
    kill "$beating" 2> /dev/null || true; wait "$beating" 2> /dev/null || true
    [ "$code" = 0 ] && state=succeeded || state=failed
    [ "$code" -le 1 ] || printf "\n✗ Stopped unexpectedly. See %s on the server.\n" "$(basename "$log")"
    for _ in $(seq 60); do save "$state" && break; sleep 2; done
    rm -rf "$work"' EXIT
  fail() { printf '\n✗ %s\n' "$*"; exit 1; }
  while :; do save running || true; sleep "$beat"; done &
  beating=$!

  echo "Release $commit to $ENVIRONMENT"
  local status base
  status=$(h history services --output json 2> /dev/null | jq -r '.[-1].status // ""') || status=""
  case "$status" in
    pending-install)
      step "Remove what an earlier first release left"
      h uninstall services --wait --timeout "$timeout" >&2 || fail "That failed."
      ;;
    pending-*)
      step "Go back from a release that was cut off"
      base=$(base_revision)
      h rollback services "$base" --wait --force-conflicts --timeout "$timeout" >&2 || fail "That failed. The services may be half changed."
      echo "done"
      ;;
  esac

  step "Prepare the databases, then replace the services"
  local last="" now helm code=0
  h upgrade --install services "$work/services" "${arguments[@]}" --rollback-on-failure --wait --force-conflicts \
    --timeout "$timeout" --history-max 10 >&2 &
  helm=$!
  while kill -0 "$helm" 2> /dev/null; do
    now=$(waiting) || now="$last"
    [ "$now" = "$last" ] || [ -z "$now" ] || echo "waiting for: $now"
    last="$now"
    troubled || true
    sleep "$poll"
  done
  wait "$helm" || code=$?
  if [ "$code" = 0 ]; then
    printf '\n✓ %s runs %s\n' "$ENVIRONMENT" "$commit"
    exit 0
  fi

  # What went wrong, from the jobs and copies of this version.
  local job result="" found
  for job in clickhouse templates keycloak; do
    k get job "setup-$job" --output json 2> /dev/null | jq -e --arg commit "$commit" '(.spec.template.spec.containers[0].image | endswith(":" + $commit)) and any(.status.conditions[]?; .type == "Failed" and .status == "True")' > /dev/null || continue
    k logs "job/setup-$job" --tail 200 > "$work/pods/setup-$job" 2> /dev/null || true
    case "$job" in
      clickhouse)
        printf '\n✗ The databases could not be prepared.\n'
        pattern=failed migrations "$work/pods/setup-$job" || true
        ;;
      templates) printf '\n✗ The templates of emails could not be copied.\n' ;;
      keycloak) printf '\n✗ Keycloak could not be set up.\n' ;;
    esac
    [ "$job" = keycloak ] || result="No service was changed."
  done
  if [ -z "$result" ] && [ -s "$work/troubled" ]; then
    printf '\n✗ These did not become healthy:\n'
    sed 's/^/  /' "$work/troubled"
    found=$(migrations "$work/pods"/* 2> /dev/null) || true
    [ -z "$found" ] || printf 'Their logs name:\n%s\n' "$found"
  fi
  for job in "$work/pods"/*; do
    [ -e "$job" ] || continue
    printf '\n── %s\n' "$(basename "$job")" >&2
    cat "$job" >&2
  done

  status=$(h history services --output json 2> /dev/null | jq -r '.[-1].status // ""') || status=""
  base=$(base_revision) || base=""
  if [ "$status" = deployed ]; then
    base=$(h get values services --revision "$base" --output json | jq -r .image.tag)
    fail "${result:-All services went back.} $ENVIRONMENT runs $base. Details: $(basename "$log") on the server."
  elif [ -z "$base" ]; then fail "It was the first release, so nothing runs. Details: $(basename "$log") on the server."
  else fail "Going back failed too, so the services may be half changed. Act now: $(basename "$log") on the server, and the runbook."; fi
}

# ── Commands ─────────────────────────────────────────────────────────────

[ $# -ge 1 ] || usage
if [ "$1" = --run ]; then run "$2"; fi
work=$(mktemp -d)

if [ "$1" = --status ]; then
  record=$(read_record) || fail "The cluster doesn't answer."
  [ "$record" != "{}" ] || { echo "Nothing was released yet."; exit 0; }
  echo "$(of commit): $(of state)"
  if [ "$(of state)" = running ]; then follow "$(of id)"; else jq -j .data.output <<< "$record"; fi
  exit
fi

start() {
  take_record
  local own="$work"
  work=$(mktemp -d)
  RELEASE_CONFIG="${RELEASE_CONFIG:-/etc/shortas/release.conf}" setsid --fork "$0" --run "$own" < /dev/null > /dev/null 2>&1 3>&-
  follow "$id"
}

case "${2:-ask}" in
  --plan)
    prepare "$1"
    printf '\nID of these changes: %s\n' "$id"
    ;;
  --approved)
    approved="${3:-}"
    [ -n "$approved" ] || usage
    record=$(read_record) || fail "The cluster doesn't answer."
    if [ "$(of id)" = "$approved" ]; then follow "$approved" "${4:-0}"; exit; fi
    prepare "$1" > /dev/null
    [ "$id" = "$approved" ] || fail "The changes are no longer the approved ones. Nothing was changed: start again."
    start
    ;;
  ask)
    [ -t 0 ] || fail "Nobody to ask: use --plan and --approved."
    prepare "$1"
    printf '\nType %s to release: ' "$ENVIRONMENT"
    read -r answer
    [ "$answer" = "$ENVIRONMENT" ] || fail "Not released."
    start
    ;;
  *) usage ;;
esac
