#!/usr/bin/env bash
# Checks scripts, charts, alerts and environments, without a cluster.
# Needs shellcheck, helm and kubeconform, and Docker for the alerts.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."

shellcheck -S warning ./*.sh development/*.sh release/*.sh server/*.sh terraform/*.sh rehearsal/*.sh setup/*.sh setup/backups/*.sh tests/*.sh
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
backups='backups.endpoint=https://nbg1.example.com,backups.region=nbg1,backups.bucket=b,backups.image=i,backups.images.endpoint=https://fsn1.example.com,backups.images.region=fsn1,backups.images.bucket=i'
render "three servers, cold storage, backups" databases --values databases/three-servers.yaml --set "clickhouse.coldStorageUrl=https://example.com/b,$backups"
render "rebuild" databases --set "$backups,postgres.archive=postgres-2,postgres.restore.from=postgres,postgres.restore.until=2027-01-31 12:00:00+00"

render "one server" monitoring
render "three servers" monitoring --values monitoring/three-servers.yaml

prometheus=$(sed -nE 's/^ *image: (prom\/prometheus:.+)/\1/p' monitoring/values.yaml)
docker run --rm --volume "$PWD/monitoring/files/alerts.yml:/tmp/alerts.yml:ro" --volume "$PWD/tests/alerts_test.yml:/tmp/alerts_test.yml:ro" \
  --entrypoint promtool "$prometheus" test rules /tmp/alerts_test.yml > /dev/null
runbook=../../docs/operate/hetzner-runbook.md
while read -r alert; do
  grep -qx "### $alert" "$runbook" || { echo "✗ $alert has no entry in $runbook" >&2; exit 1; }
  [ "$alert" = CustomerCertificateNotRenewed ] || grep -q "$alert" tests/alerts_test.yml || { echo "✗ $alert is not in tests/alerts_test.yml" >&2; exit 1; }
done < <(sed -nE 's/^ *- alert: //p' monitoring/files/*.yml)
echo "✓ alerts"

for folder in environments/*/; do
  name=$(basename "$folder") stage=()
  case "$(cat "$folder/stage")" in
    one-server) ;;
    three-servers) stage=(three-servers.yaml) ;;
    *) echo "✗ $folder/stage must be one-server or three-servers" >&2; exit 1 ;;
  esac
  for chart in databases services monitoring; do
    more=()
    [ ${#stage[@]} = 0 ] || more=(--values "$chart/${stage[0]}")
    case "$chart" in services) more+=(--set image.tag=0) ;; databases) more+=(--set backups.image=i) ;; esac
    render "environment $name" "$chart" "${more[@]}" --values "$folder/$chart.yaml"
  done
done
