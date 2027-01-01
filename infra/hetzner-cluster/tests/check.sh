#!/usr/bin/env bash
# Checks scripts, charts and environments, without a cluster.
# Needs shellcheck, helm and kubeconform.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."

shellcheck -S warning ./*.sh development/*.sh release/*.sh setup/*.sh tests/*.sh
echo "✓ scripts"

# Kinds that aren't part of Kubernetes have no schema here.
valid() { kubeconform -strict -ignore-missing-schemas -kubernetes-version 1.35.0; }
render() { # name, chart, arguments
  local name="$1" chart="$2"
  shift 2
  helm lint --quiet "$chart" "$@" > /dev/null
  helm template "$chart" "$chart" --namespace shortas "$@" 2> /dev/null | valid
  echo "✓ $chart: $name"
}
# What the values don't contain, because it depends on the environment
example=(--set 'image.tag=0,domain=example.com,shortLinks.ipv4={192.0.2.1},certificates.email=a@example.com,objectStorage.bucket=b,email.host=mail.example.com,email.from=a@example.com')
all=("${example[@]}" --set 'billing.enabled=true,billing.pro=p,billing.agency=a,certificates.accountSecret=cert-bot-account')
render "one server" services "${example[@]}"
render "one server, everything on" services "${all[@]}"
render "three servers" services --values services/three-servers.yaml "${all[@]}"
render "one server" databases
render "three servers, cold storage" databases --values databases/three-servers.yaml --set clickhouse.coldStorageUrl=https://example.com/b

for folder in environments/*/; do
  name=$(basename "$folder") stage=()
  case "$(cat "$folder/stage")" in
    one-server) ;;
    three-servers) stage=(three-servers.yaml) ;;
    *) echo "✗ $folder/stage must be one-server or three-servers" >&2; exit 1 ;;
  esac
  for chart in databases services; do
    more=()
    [ ${#stage[@]} = 0 ] || more=(--values "$chart/${stage[0]}")
    [ "$chart" != services ] || more+=(--set image.tag=0)
    render "environment $name" "$chart" "${more[@]}" --values "$folder/$chart.yaml"
  done
done
