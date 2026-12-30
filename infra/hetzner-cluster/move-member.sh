#!/usr/bin/env bash
# Moves one member of RabbitMQ, NATS or ClickHouse's Keeper to another server, while the other two
# keep working. It starts there empty and gets everything from them.
# Usage: move-member.sh rabbitmq|nats|keeper 0|1|2
set -euo pipefail

app="${1:-}" number="${2:-}" namespace="${NAMESPACE:-shortas}"
if [[ ! "$app" =~ ^(rabbitmq|nats|keeper)$ || ! "$number" =~ ^[012]$ ]]; then
  sed -n '2,4p' "$0"
  exit 2
fi
pod="$app-$number" claim="data-$app-$number" other="$app-$(((number + 1) % 3))"
k() { kubectl --namespace "$namespace" "$@"; }
rabbit() { k exec "$1" --container rabbitmq -- "${@:2}"; }

# Two members are needed for a majority, so all three must be there now.
ready() { [ "$(k get statefulset "$app" -o jsonpath='{.status.readyReplicas}')" = 3 ]; }
# Complete: every queue or stream has its three copies, up to date.
complete() {
  ready || return 1
  if [ "$app" = rabbitmq ]; then
    # Number of queues with fewer than three members online
    [ "$(rabbit "$other" rabbitmqctl -q --no-table-headers list_queues type online 2>/dev/null |
      awk '$1 == "quorum" { t = $0; if (gsub(/rabbit@/, "", t) < 3) n++ } END { print n + 0 }')" = 0 ]
  elif [ "$app" = keeper ]; then
    # The leader knows how many followers have everything.
    local n synced=0
    for n in 0 1 2; do
      synced=$((synced + $(k exec "keeper-$n" -- bash -c 'exec 3<>/dev/tcp/localhost/9181; printf mntr >&3; cat <&3' 2>/dev/null |
        awk '$1 == "zk_synced_followers" { n = int($2) } END { print n + 0 }')))
    done
    [ "$synced" = 2 ]
  else
    local n
    for n in 0 1 2; do
      k exec "nats-$n" -- wget -qO- http://localhost:8222/healthz >/dev/null 2>&1 || return 1
    done
  fi
}
wait_for() { # description, seconds, command
  local end=$((SECONDS + $2))
  until "${@:3}"; do
    [ $SECONDS -lt $end ] || { echo "Timed out: $1. Don't move another member before this is solved." >&2; exit 1; }
    sleep 2
  done
}

complete || { echo "$app isn't complete, so no member can be missed. Nothing was changed." >&2; exit 1; }
server=$(k get pod "$pod" -o jsonpath='{.spec.nodeName}')
volume=$(k get pvc "$claim" -o jsonpath='{.spec.volumeName}')
others=$(kubectl get nodes --no-headers | awk -v s="$server" '$1 != s && $2 == "Ready"' | wc -l)
[ "$others" -gt 0 ] || { echo "There is no other server that can take $pod. Nothing was changed." >&2; exit 1; }

echo "Moving $pod away from $server"
kubectl cordon "$server" >/dev/null
trap 'kubectl uncordon "$server" >/dev/null' EXIT

if [ "$app" = rabbitmq ]; then
  # The others would refuse an empty member with a name they know.
  name=$(k exec "$pod" --container rabbitmq -- printenv RABBITMQ_NODENAME)
  rabbit "$pod" rabbitmq-upgrade -q await_online_quorum_plus_one --timeout 120
  rabbit "$pod" rabbitmqctl -q stop_app
  rabbit "$other" rabbitmqctl -q forget_cluster_node "$name"
fi
k delete pvc "$claim" --wait=false >/dev/null
k delete pod "$pod" >/dev/null

placed() { [ -n "$(k get pod "$pod" -o jsonpath='{.spec.nodeName}' 2>/dev/null)" ]; }
wait_for "$pod finds a server" 120 placed
new=$(k get pod "$pod" -o jsonpath='{.spec.nodeName}')
echo "$pod starts on $new"
wait_for "$pod starts" 600 ready
if [ "$app" = rabbitmq ]; then
  rabbit "$other" rabbitmq-queues -q grow "$name" all >/dev/null
fi
wait_for "$pod gets its copies" 3600 complete

# Only now is the old copy superfluous. This also deletes its files.
kubectl patch pv "$volume" --patch '{"spec":{"persistentVolumeReclaimPolicy":"Delete"}}' >/dev/null
echo "$pod is complete on $new"
