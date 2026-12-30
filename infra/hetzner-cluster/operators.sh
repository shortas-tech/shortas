#!/usr/bin/env bash
# Installs or updates the operators that the chart of the databases needs.
# Usage: operators.sh [copies of each operator]
#
# Use 2 copies with three servers. An operator that is lost together with the
# main copy of its database can't choose a new one until it runs elsewhere.
set -euo pipefail

copies="${1:-1}"

helm upgrade --install cnpg cloudnative-pg \
  --repo https://cloudnative-pg.github.io/charts --version 0.30.0 \
  --namespace cnpg-system --create-namespace --wait --timeout 5m \
  --set replicaCount="$copies" --values - <<'EOF'
priorityClassName: system-cluster-critical
resources:
  requests: { cpu: 50m, memory: 128Mi }
  limits: { memory: 256Mi }
affinity:
  podAntiAffinity:
    requiredDuringSchedulingIgnoredDuringExecution:
      - topologyKey: kubernetes.io/hostname
        labelSelector:
          matchLabels: { app.kubernetes.io/name: cloudnative-pg }
        matchLabelKeys: [pod-template-hash]
EOF

# MongoDB. This operator only looks after the namespace it is in.
helm upgrade --install psmdb psmdb-operator \
  --repo https://percona.github.io/percona-helm-charts --version 1.24.0 \
  --namespace shortas --create-namespace --wait --timeout 5m \
  --set replicaCount="$copies" --set disableTelemetry=true --values - <<'EOF'
resources:
  requests: { cpu: 50m, memory: 128Mi }
  limits: { memory: 256Mi }
affinity:
  podAntiAffinity:
    requiredDuringSchedulingIgnoredDuringExecution:
      - topologyKey: kubernetes.io/hostname
        labelSelector:
          matchLabels: { app.kubernetes.io/name: psmdb-operator }
        matchLabelKeys: [pod-template-hash]
EOF
