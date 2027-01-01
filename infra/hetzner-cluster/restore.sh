#!/usr/bin/env bash
# Restores a backup. Run it where kubectl reaches the cluster, such as on a server.
#
#   restore.sh postgres beside [moment]     a second database next to the running one,
#   restore.sh mongodb beside [moment]      to look into it or copy something back
#   restore.sh clickhouse beside [backup]   database shortas_restored on the same server
#   restore.sh images replace [moment]      brings back what is missing or different
#   restore.sh mongodb replace [moment]     overwrites everything: for a new cluster
#   restore.sh clickhouse replace [backup]  only where the database doesn't exist yet
#   restore.sh remove                       deletes what "beside" created
#
# PostgreSQL and MongoDB know a change after 5 minutes at most.
# A moment is in UTC, such as "2027-01-31 12:00:00". Without one it is the newest.
# To replace PostgreSQL, follow "Rebuilding" in docs/operate/hetzner-runbook.md.
set -euo pipefail

usage() { sed -n '2,/^set -euo/{/^set/d;s/^# \{0,1\}//p}' "$0" >&2; exit 2; }
fail() { echo "✗ $*" >&2; exit 1; }
k() { kubectl --namespace shortas "$@"; }

what="${1:-}" how="${2:-}" moment="${3:-}"
case "$what $how" in
  "postgres beside" | "mongodb beside" | "mongodb replace" | "images replace")
    [[ -z "$moment" || "$moment" =~ ^[0-9]{4}-[0-9]{2}-[0-9]{2}\ [0-9]{2}:[0-9]{2}:[0-9]{2}$ ]] || usage ;;
  "clickhouse beside" | "clickhouse replace")
    [[ -z "$moment" || "$moment" =~ ^[0-9]{8}/[A-Za-z0-9-]+$ ]] || usage ;;
  "remove ") ;;
  *) usage ;;
esac

if [ "$how" = replace ]; then
  echo "This changes $what in $(kubectl config current-context)."
  read -r -p "Type the name of what to replace to go on: " answer
  [ "$answer" = "$what" ] || fail "Nothing was changed."
fi

# Runs a script of a backup job, with the settings and secrets of that job.
job() { # name, arguments
  local cronjob="backup-$1" name
  name="restore-$1-$(date +%s)"
  shift
  k get cronjob "$cronjob" --output json | jq --arg name "$name" '
    {apiVersion: "batch/v1", kind: "Job", metadata: {name: $name}, spec: .spec.jobTemplate.spec}
    | .spec.backoffLimit = 0
    | .spec.template.spec.containers[0].command += $ARGS.positional' --args -- "$@" | k apply --filename - > /dev/null
  until [ -n "$(k get job "$name" --output jsonpath='{.status.ready}{.status.succeeded}{.status.failed}' | tr -d 0)" ]; do sleep 1; done
  k logs --follow "job/$name"
  k wait "job/$name" --for condition=Complete --timeout 30s > /dev/null || fail "It failed: kubectl -n shortas logs job/$name"
}

mongodb() { # cluster
  local folder
  # Full copies are named by their time. The newest one before the moment.
  folder=$(k exec deploy/backups-watch -- bash -c 'aws --endpoint-url "$BACKUPS_ENDPOINT" --region "$BACKUPS_REGION" s3 ls "s3://$BACKUPS_BUCKET/mongodb/"' \
    | awk -v until="${moment:+${moment/ /T}Z}" '$NF ~ /Z\.pbm\.json$/ { name = $NF; sub(/\.pbm\.json$/, "", name); if (until == "" || name < until) print name }' | sort | tail -n 1)
  [ -n "$folder" ] || fail "There is no full copy from before that moment."
  name="restore-$(date +%s)"
  k get perconaservermongodb mongodb --output json | jq --arg cluster "$1" --arg name "$name" --arg folder "$folder" --arg moment "$moment" '
    .spec.backup.storages.backups.minio as $storage | {
      apiVersion, kind: "PerconaServerMongoDBRestore", metadata: {name: $name},
      spec: {
        clusterName: $cluster,
        pitr: (if $moment == "" then {type: "latest"} else {type: "date", date: $moment} end),
        backupSource: {type: "logical", destination: "s3://\($storage.bucket)/\($storage.prefix)/\($folder)", minio: $storage}
      }}' | k apply --filename - > /dev/null
  echo "Restoring the full copy of $folder and the changes after it"
  while true; do
    state=$(k get perconaservermongodbrestore "$name" --output jsonpath='{.status.state}')
    case "$state" in
      ready) break ;;
      error | rejected) fail "$(k get perconaservermongodbrestore "$name" --output jsonpath='{.status.error}')" ;;
    esac
    sleep 3
  done
  echo "✓ MongoDB is restored in $1"
}

case "$what $how" in
  "postgres beside")
    k get cluster.postgresql.cnpg.io postgres-restored > /dev/null 2>&1 && fail "There is one already. Delete it with: $0 remove"
    k get cluster.postgresql.cnpg.io postgres --output json | jq --arg moment "$moment" '{
      apiVersion, kind, metadata: {name: "postgres-restored"},
      spec: {
        instances: 1, imageName: .spec.imageName, storage: .spec.storage, resources: .spec.resources,
        bootstrap: {recovery: ({source: "backup"} + if $moment == "" then {} else {recoveryTarget: {targetTime: "\($moment)+00"}} end)},
        externalClusters: [{name: "backup", plugin: {name: "barman-cloud.cloudnative-pg.io", parameters: {
          barmanObjectName: "backups", serverName: .spec.plugins[0].parameters.serverName}}}]
      }}' | k apply --filename - > /dev/null
    k wait cluster.postgresql.cnpg.io/postgres-restored --for condition=Ready --timeout 60m
    echo "✓ PostgreSQL is restored: kubectl -n shortas exec -it postgres-restored-1 -c postgres -- psql shortas"
    ;;
  "mongodb beside")
    k get perconaservermongodb mongodb-restored > /dev/null 2>&1 && fail "There is one already. Delete it with: $0 remove"
    # It keeps no backups of its own, and its tool gets another folder.
    k get perconaservermongodb mongodb --output json | jq '{
      apiVersion, kind, metadata: {name: "mongodb-restored"},
      spec: (.spec | .unsafeFlags.replsetSize = true | .replsets[0].size = 1
        | .backup.pitr = {enabled: false} | .backup.tasks = []
        | .backup.storages.backups.minio.prefix = "mongodb-restored")}' | k apply --filename - > /dev/null
    k wait perconaservermongodb/mongodb-restored --for 'jsonpath={.status.state}=ready' --timeout 15m
    mongodb mongodb-restored
    ;;
  "mongodb replace") mongodb mongodb ;;
  "clickhouse beside") job clickhouse restore beside ${moment:+"$moment"} ;;
  "clickhouse replace") job clickhouse restore replace ${moment:+"$moment"} ;;
  "images replace") job images restore ${moment:+"${moment/ /T}Z"} ;;
  "remove ")
    k delete cluster.postgresql.cnpg.io/postgres-restored perconaservermongodb/mongodb-restored --ignore-not-found
    k delete persistentvolumeclaims --selector 'app.kubernetes.io/instance=mongodb-restored' --ignore-not-found
    job clickhouse remove
    echo "✓ The volumes stay on the server until somebody deletes them: kubectl get persistentvolumes"
    ;;
esac
