#!/usr/bin/env bash
# Prepares a server for releases: a user of its own for them, its access to the
# cluster, and what GitHub's two keys may do. Run it as root on every server, and
# again after a change of release/. A second run changes nothing.
# Usage: install.sh <environment>
#
# The public halves of the keys are environments/<environment>/github-plan.pub
# and github-release.pub. Without them, releases only work on the server itself.
# Needs git, jq, curl, helm, kubectl and sshd.
set -euo pipefail

environment="${1:?usage: install.sh <environment>}"
here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
folder="$here/../environments/$environment"
[ -d "$folder" ] || { echo "✗ There is no environment $environment." >&2; exit 1; }
export KUBECONFIG="${KUBECONFIG:-/etc/rancher/k3s/k3s.yaml}"
origin="${ORIGIN:-https://github.com/shortas-tech/shortas.git}"
user=shortas-release home=/var/lib/shortas-release code=/usr/local/lib/shortas-release logs=/var/log/shortas-release

id "$user" > /dev/null 2>&1 || useradd --system --create-home --home-dir "$home" --shell /bin/bash "$user"
usermod --password '*' "$user" # no password, but keys work
install -d -m 755 /etc/shortas "$code"
install -d -m 700 -o "$user" -g "$user" "$logs"
# Owned by root, so that a release can't change them.
install -m 755 "$here/release.sh" "$here/ssh.sh" "$code/"
as_user() { setpriv --reuid "$user" --regid "$user" --init-groups env HOME="$home" "$@"; }

[ -d "$home/repository.git" ] || as_user git clone --quiet --bare --single-branch --branch main "$origin" "$home/repository.git"
as_user git -C "$home/repository.git" remote set-url origin "$origin"

kubectl --namespace shortas apply --filename "$here/access.yaml" > /dev/null
for _ in $(seq 30); do
  token=$(kubectl --namespace shortas get secret release-token --output 'jsonpath={.data.token}' | base64 -d)
  [ -z "$token" ] || break
  sleep 1
done
[ -n "$token" ] || { echo "✗ The cluster gave no token for releases." >&2; exit 1; }
kubectl config view --minify --raw --output json | TOKEN="$token" jq '{apiVersion, kind, "current-context": "release",
  clusters: [{name: "cluster", cluster: .clusters[0].cluster}], users: [{name: "release", user: {token: env.TOKEN}}],
  contexts: [{name: "release", context: {cluster: "cluster", user: "release", namespace: "shortas"}}]}' \
  | install -m 600 -o "$user" -g "$user" /dev/stdin "$home/kubeconfig"

cat > /etc/shortas/release.conf << CONF
ENVIRONMENT=$environment
REPOSITORY=$home/repository.git
KUBECONFIG=$home/kubeconfig
LOGS=$logs
CONF
# Settings that only tests need
if [ -n "${REGISTRY_SCHEME:-}" ]; then echo "REGISTRY_SCHEME=$REGISTRY_SCHEME" >> /etc/shortas/release.conf; fi
if [ -n "${TIMEOUT:-}" ]; then echo "TIMEOUT=$TIMEOUT" >> /etc/shortas/release.conf; fi

keys=$(for kind in plan release; do
  [ ! -s "$folder/github-$kind.pub" ] || printf 'restrict,command="%s/ssh.sh %s" %s\n' "$code" "$kind" "$(cut -d ' ' -f 1,2 "$folder/github-$kind.pub")"
done)
install -m 644 /dev/stdin /etc/shortas/release.keys <<< "$keys"
cat > /etc/ssh/sshd_config.d/10-shortas-release.conf << CONF
Match User $user
  AuthorizedKeysFile /etc/shortas/release.keys
  AuthenticationMethods publickey
  DisableForwarding yes
  PermitTTY no
  PermitUserRC no
CONF
sshd -t
if [ -d /run/systemd/system ]; then systemctl reload ssh; else pkill -HUP -o -x sshd || true; fi

cat > /usr/local/bin/shortas-release << CONF
#!/bin/sh
# As the user for releases: see release.sh --help
exec setpriv --reuid $user --regid $user --init-groups $code/release.sh "\$@"
CONF
chmod 755 /usr/local/bin/shortas-release
echo "✓ This server releases $environment: shortas-release <commit>"
