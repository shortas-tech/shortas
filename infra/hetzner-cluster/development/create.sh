#!/usr/bin/env bash
# Creates everything in a cluster on this computer, with made-up secrets.
# Usage: create.sh <commit whose images to use> [monitoring]
#
# Needs Docker, kubectl, helm, k3d, jq and about 8 GB of free memory. Images that
# aren't on this computer are downloaded.
#
# Afterwards short links are at 127.0.0.1:18080 and 18443, and our own names, such
# as app.shortas.test, at 127.0.0.1:19080 and 19443. Remove everything with
# `docker rm -f shortas-load-balancers; k3d cluster delete shortas`.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."

commit="${1:?usage: create.sh <commit> [monitoring]}"
registry=ghcr.io/shortas-tech/shortas

k3d cluster create shortas --image rancher/k3s:v1.37.4-k3s1 --servers 1 --no-lb --wait \
  --k3s-arg '--cluster-init@server:0' --k3s-arg '--disable=servicelb@server:*' \
  --k3s-arg '--kube-proxy-arg=healthz-bind-address=0.0.0.0@server:*'
# Never touch another cluster.
kubectl() { command kubectl --context k3d-shortas "$@"; }
helm() { command helm --kube-context k3d-shortas "$@"; }
export -f kubectl helm

images=()
for image in $(jq -r '.[].service' ../../.github/images.json); do
  case "$image" in db-setup | fluvio-cli | billing-sync) continue ;; esac
  images+=("$registry/$image:$commit")
  docker image inspect "${images[-1]}" > /dev/null 2>&1 || docker pull --quiet "${images[-1]}"
done
k3d image import --cluster shortas "${images[@]}"

./operators.sh

random() { openssl rand -hex 16; }
secret() { # name key=value...
  local name="$1"
  shift
  kubectl --namespace shortas create secret generic "$name" "${@/#/--from-literal=}"
}
for user in shortas keycloak; do
  kubectl --namespace shortas create secret generic "postgres-$user" --type kubernetes.io/basic-auth \
    --from-literal="username=$user" --from-literal="password=$(random)"
done
secret mongodb-shortas "password=$(random)"
secret rabbitmq "password=$(random)" "erlang-cookie=$(random)"
secret clickhouse "password=$(random)"
secret redis "password=$(random)"
secret keycloak-admin username=admin "password=$(random)" administrators=
storage_user=$(random) storage_password=$(random)
secret object-storage "access-key=$storage_user" "secret-key=$storage_password"
# In production this is another storage, with a key of its own.
secret backups "AWS_ACCESS_KEY_ID=$storage_user" "AWS_SECRET_ACCESS_KEY=$storage_password"
secret domains "txt-secret=$(random)"

sed "s|SETUP_IMAGE|$registry/cluster-setup:$commit|" development/stand-ins.yaml | kubectl --namespace shortas apply --filename -
kubectl --namespace shortas apply --filename development/mail.yaml
helm install databases databases --namespace shortas --values environments/development/databases.yaml \
  --set "backups.image=$registry/cluster-setup:$commit" --wait --timeout 10m
# Their operators create these two after Helm is done.
kubectl --namespace shortas wait cluster.postgresql.cnpg.io/postgres --for condition=Ready --timeout 5m
kubectl --namespace shortas wait perconaservermongodb/mongodb --for 'jsonpath={.status.state}=ready' --timeout 5m
kubectl --namespace shortas wait job/bucket --for condition=Complete --timeout 5m

helm install services services --namespace shortas --values environments/development/services.yaml \
  --set image.tag="$commit" --wait --timeout 10m

# Stands in for the two load balancers, with the PROXY header they add.
docker run --detach --name shortas-load-balancers --network k3d-shortas --restart unless-stopped \
  --publish 127.0.0.1:18080:8080 --publish 127.0.0.1:18443:8443 \
  --publish 127.0.0.1:19080:9080 --publish 127.0.0.1:19443:9443 \
  --volume "$PWD/development/load-balancers.cfg:/usr/local/etc/haproxy/haproxy.cfg:ro" haproxy:3.2.31-alpine

if [ "${2:-}" = monitoring ]; then
  kubectl create namespace monitoring
  # Nobody listens for the sign of life here.
  kubectl --namespace monitoring create secret generic monitoring --from-literal=email-password=none \
    --from-literal=hcloud-token=none --from-literal=sign-of-life-url=http://localhost:9/ \
    --from-literal="storage-access-key=$storage_user" --from-literal="storage-secret-key=$storage_password"
  helm install monitoring monitoring --namespace monitoring --values environments/development/monitoring.yaml --wait --timeout 5m
fi
