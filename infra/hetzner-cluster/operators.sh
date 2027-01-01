#!/usr/bin/env bash
# Installs or updates what the two charts need: the operators of PostgreSQL and
# MongoDB, PostgreSQL's backups, cert-manager for the certificates of our own names, and the settings
# of Traefik, which is part of k3s.
# Usage: operators.sh [copies of each]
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

helm upgrade --install cert-manager cert-manager \
  --repo https://charts.jetstack.io --version v1.22.0 \
  --namespace cert-manager --create-namespace --wait --timeout 5m \
  --set crds.enabled=true --set replicaCount="$copies" --values - <<'EOF'
resources: &resources
  requests: { cpu: 10m, memory: 64Mi }
  limits: { memory: 256Mi }
webhook: { resources: *resources }
cainjector: { resources: *resources }
EOF

# PostgreSQL's backups. PostgreSQL's operator does nothing for a database while
# this is away, so it must survive a lost server too. Needs cert-manager.
helm upgrade --install barman plugin-barman-cloud \
  --repo https://cloudnative-pg.github.io/charts --version 0.9.0 \
  --namespace cnpg-system --wait --timeout 5m \
  --set replicaCount="$copies" --values - <<'EOF'
priorityClassName: system-cluster-critical
resources:
  requests: { cpu: 10m, memory: 64Mi }
  limits: { memory: 256Mi }
affinity:
  podAntiAffinity:
    requiredDuringSchedulingIgnoredDuringExecution:
      - topologyKey: kubernetes.io/hostname
        labelSelector:
          matchLabels: { app.kubernetes.io/name: plugin-barman-cloud }
        matchLabelKeys: [pod-template-hash]
EOF

# Traefik gets connections from a load balancer through the servers, with a
# PROXY header that names the visitor. It believes only the servers: the first
# two addresses of each one's part of the network, 10.42.<n>.0/24.
trusted=$(for n in $(seq 0 255); do printf '"10.42.%d.0/31",' "$n"; done)
kubectl apply --filename - <<EOF
apiVersion: helm.cattle.io/v1
kind: HelmChartConfig
metadata:
  name: traefik
  namespace: kube-system
spec:
  valuesContent: |
    deployment: { replicas: $copies }
    podDisruptionBudget: { enabled: true, maxUnavailable: 1 }
    updateStrategy: { rollingUpdate: { maxUnavailable: 0, maxSurge: 1 } }
    resources:
      requests: { cpu: 100m, memory: 128Mi }
      limits: { memory: 512Mi }
    topologySpreadConstraints:
      - maxSkew: 1
        topologyKey: kubernetes.io/hostname
        whenUnsatisfiable: ScheduleAnyway
        labelSelector:
          matchLabels: { app.kubernetes.io/name: traefik }
    service:
      spec: { type: NodePort, externalTrafficPolicy: Cluster }
    # The images of links are in Object Storage, which is outside.
    providers:
      kubernetesCRD: { allowExternalNameServices: true }
    ports:
      web:
        nodePort: 31080
        proxyProtocol: { trustedIPs: [${trusted%,}] }
      websecure:
        nodePort: 31443
        proxyProtocol: { trustedIPs: [${trusted%,}] }
        # Copies that stop still answer while load balancers notice.
        transport: { lifeCycle: { requestAcceptGraceTimeout: 10, graceTimeOut: 10 } }
EOF
