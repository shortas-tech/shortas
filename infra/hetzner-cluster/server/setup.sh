#!/usr/bin/env bash
# Prepares a server and makes it part of the cluster. Run it as root on the
# server, from a clone of the repository. A second run changes nothing and
# interrupts nothing; run it again after changing this folder or servers.json.
# Usage: setup.sh <environment> <name of this server> [name of a server to join]
#
# Without a third argument it starts a new cluster, or keeps the one it is in.
# Needs Debian 13 or Ubuntu 24.04, and these two files, readable only by root:
#   /etc/shortas/age.key        decrypts the secrets of the environment
#   /etc/shortas/servers.json   {"servers": {"one": "<public IPv4>", ...},
#                                "loadBalancers": ["<address or range>", ...],
#                                "mirrored": true}
# "mirrored" is false only for rehearsals on cloud servers, which have one disk.
set -euo pipefail

K3S=v1.37.4+k3s1
K3S_SUM=ad6b0a993104a25431e33689048daa021c446e0dbe084da22ab3efe4cea65107
K3S_INSTALL_SUM=ed01f89fd977bf20ac1516bbebf8370bf3ddbaa55dac8aba610956a4c78cc00b
HELM=v4.3.3
HELM_SUM=6cdf79e68da335e67f615c89c9ff090ff4733dbfef5ee8fd5f93ffbdd7460656
SOPS=v3.13.3
SOPS_SUM=e5bec3346a873ae91d871550f3e698c1aad962aff462a080e40f25fde17fef6b
AGE=v1.4.0
AGE_SUM=63d2f666efd5456eff86c956449ecb322f2b6eb6c5a5af4714ebb318650867cd

fail() { echo "✗ $*" >&2; exit 1; }
changes=0
changed() { echo "  changed: $*"; changes=$((changes + 1)); }
# Writes its input to a file, if the file is different. True if it was.
put() { # mode, path
  local new
  new=$(mktemp)
  cat > "$new"
  if cmp -s "$new" "$2" && [ "$(stat -c %a "$2")" = "$1" ]; then rm "$new"; return 1; fi
  install -D -m "$1" "$new" "$2"
  rm "$new"
  changed "$2"
}

[ $# -ge 2 ] || { sed -n '5p' "$0" >&2; exit 2; }
environment="$1" name="$2" first="${3:-}"
here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
cluster="$here/.." known=/etc/shortas/servers.json
[ "$(id -u)" = 0 ] || fail "Run it as root."
[ -d "$cluster/environments/$environment" ] || fail "There is no environment $environment."
for file in /etc/shortas/age.key "$known"; do
  [ -s "$file" ] || fail "$file is missing. The top of this script says what it is."
  chmod 600 "$file"
done
# Without a key nobody could sign in after this.
[ -s /root/.ssh/authorized_keys ] || fail "root has no SSH key in /root/.ssh/authorized_keys."

echo "Software"
export DEBIAN_FRONTEND=noninteractive
packages=(ca-certificates curl git iptables jq mdadm nftables openssh-server smartmontools unattended-upgrades wireguard-tools)
missing=()
for package in "${packages[@]}"; do
  [ "$(dpkg-query --show --showformat '${Status}' "$package" 2> /dev/null)" = "install ok installed" ] || missing+=("$package")
done
if [ ${#missing[@]} -gt 0 ]; then
  apt-get update -qq
  # All updates at once, while nothing runs here yet.
  [ -e /usr/local/bin/k3s ] || apt-get upgrade -qq -y > /dev/null
  apt-get install -qq -y --no-install-recommends "${missing[@]}" > /dev/null
  changed "${missing[*]}"
fi
# Later ones come every night. A restart of the server is left to a person.
put 644 /etc/apt/apt.conf.d/52shortas << 'CONF' || true
APT::Periodic::Update-Package-Lists "1";
APT::Periodic::Unattended-Upgrade "1";
Unattended-Upgrade::Automatic-Reboot "false";
CONF

download() { # version, sum, path of the program, URL, how to unpack it to stdout
  local file
  [ "$(cat "/etc/shortas/versions/$(basename "$3")" 2> /dev/null)" = "$1" ] && [ -x "$3" ] && return 0
  file=$(mktemp)
  curl -sSfL --retry 3 --output "$file" "$4"
  sha256sum --check --quiet <<< "$2  $file" || fail "$4 isn't the file it should be."
  # Replaced in one step, so that a running program isn't disturbed.
  "${@:5}" < "$file" > "$3.new"
  chmod 755 "$3.new"
  mv "$3.new" "$3"
  rm "$file"
  mkdir -p /etc/shortas/versions
  echo "$1" > "/etc/shortas/versions/$(basename "$3")"
  changed "$3 $1"
}
download "$HELM" "$HELM_SUM" /usr/local/bin/helm "https://get.helm.sh/helm-$HELM-linux-amd64.tar.gz" tar -xzO linux-amd64/helm
download "$SOPS" "$SOPS_SUM" /usr/local/bin/sops "https://github.com/getsops/sops/releases/download/$SOPS/sops-$SOPS.linux.amd64" cat
download "$AGE" "$AGE_SUM" /usr/local/bin/age "https://github.com/FiloSottile/age/releases/download/$AGE/age-$AGE-linux-amd64.tar.gz" tar -xzO age/age

jq -e '(.servers | type == "object" and length != 2) and (.loadBalancers | type == "array" and length > 0)' "$known" > /dev/null \
  || fail "$known needs one or three servers, never two, and the load balancers."
address=$(jq -r --arg name "$name" '.servers[$name] // empty' "$known")
[ -n "$address" ] || fail "$known doesn't contain $name."
outside=$(ip -json address | jq -r --arg address "$address" '.[] | select(any(.addr_info[]; .local == $address)).ifname')
[ -n "$outside" ] || fail "This server doesn't have the address $address of $name."

echo "Disks"
if [ "$(jq .mirrored "$known")" != false ]; then
  # PKNAME of every layer below / leads to the disks. A mirror is among them.
  grep -q raid1 <<< "$(lsblk --inverse --noheadings --output TYPE "$(findmnt --noheadings --output SOURCE /)")" || fail "/ is not on mirrored disks."
  ! grep -qE '\[U*_[U_]*\]' /proc/mdstat || fail "A mirror lacks a disk: see /proc/mdstat."
fi

echo "System"
[ "$(hostname)" = "$name" ] || { hostnamectl set-hostname "$name" && changed "name of the server"; }
if put 644 /etc/sysctl.d/90-shortas.conf << 'CONF'
# Elasticsearch needs the first. The others are for many containers.
vm.max_map_count = 1048576
fs.inotify.max_user_instances = 8192
fs.inotify.max_user_watches = 524288
CONF
then sysctl --quiet --load /etc/sysctl.d/90-shortas.conf; fi
if put 644 /etc/ssh/sshd_config.d/00-shortas.conf << 'CONF'
PasswordAuthentication no
KbdInteractiveAuthentication no
PermitRootLogin prohibit-password
CONF
then
  mkdir -p /run/sshd
  sshd -t && systemctl reload ssh
fi

echo "Firewall"
# Before Kubernetes redirects packets (-100), but after the kernel has found out
# to which connection they belong (-200). Only what comes from outside is looked
# at, not what containers and servers' programs send.
others=$(jq -r --arg name "$name" '[.servers | to_entries[] | select(.key != $name).value] | join(", ")' "$known")
balancers=$(jq -r '.loadBalancers | join(", ")' "$known")
between=
[ -z "$others" ] || between="ip saddr { $others } tcp dport { 2379, 2380, 6443, 10250 } accept
    ip saddr { $others } udp dport 51820 accept"
if put 600 /etc/shortas/firewall.nft << CONF
table inet shortas
delete table inet shortas
table inet shortas {
  chain outside {
    type filter hook prerouting priority -150; policy accept;
    iifname != "$outside" accept
    ct state established,related accept
    meta l4proto { icmp, ipv6-icmp } accept
    udp sport 67 udp dport 68 accept
    # Administration and releases, by key
    tcp dport 22 accept
    # The cluster: its API, its database, and the network between containers
    $between
    # Short links and our names, and the check whether this server works
    ip saddr { $balancers } tcp dport { 30080, 30443, 31080, 31443, 10256 } accept
    drop
  }
}
CONF
then firewall=restart; else firewall=start; fi
put 644 /etc/systemd/system/shortas-firewall.service << 'CONF' && systemctl daemon-reload
[Unit]
Description=Firewall of Shortas
Before=network-pre.target k3s.service
Wants=network-pre.target

[Service]
Type=oneshot
RemainAfterExit=yes
ExecStart=/usr/sbin/nft --file /etc/shortas/firewall.nft

[Install]
WantedBy=multi-user.target
CONF
systemctl enable --quiet shortas-firewall
systemctl "$firewall" shortas-firewall
nft list table inet shortas > /dev/null || fail "The firewall is not on."

echo "Cluster"
secret() { SOPS_AGE_KEY_FILE=/etc/shortas/age.key "$cluster/secrets.sh" value "$environment" "$@"; }
setting() { sed -nE "/^backups:/,/^[a-z]/s/^  $1: *\"?([^\" ]+)\"?.*/\1/p" "$cluster/environments/$environment/databases.yaml"; }
token=$(secret server cluster-token)
endpoint=$(setting endpoint)
member=/var/lib/rancher/k3s/server/db/etcd/member
if [ -n "$first" ]; then
  join=$(jq -r --arg name "$first" '.servers[$name] // empty' "$known")
  [[ -n "$join" && "$join" != "$address" ]] || fail "$known doesn't contain another server $first."
elif [ ! -e "$member" ] && [ "$(jq '.servers | length' "$known")" != 1 ]; then
  fail "Name a server to join. A new cluster starts with one server in $known."
fi
config=$(cat << CONF
# From server/setup.sh
node-name: $name
node-ip: $address
token: $token
# Traffic between containers on different servers is encrypted.
flannel-backend: wireguard-native
flannel-iface: $outside
# Hetzner's load balancers are used instead. They ask port 10256 of each server.
disable: [servicelb]
kube-proxy-arg: [healthz-bind-address=0.0.0.0]
secrets-encryption: true
write-kubeconfig-mode: "600"
# A server that is silent for 30 seconds, three missed signs of life, gets no more
# connections. Its containers are started elsewhere a minute later, not five.
kube-controller-manager-arg: [node-monitor-grace-period=30s]
kube-apiserver-arg: [default-not-ready-toleration-seconds=60, default-unreachable-toleration-seconds=60]
# Kept free for the system and the cluster itself
kubelet-arg: ["system-reserved=cpu=500m,memory=2Gi"]
etcd-snapshot-schedule-cron: "0 */12 * * *"
# Seven days
etcd-snapshot-retention: 14
CONF
)
if [ -n "$endpoint" ]; then
  config+="
etcd-s3: true
etcd-s3-endpoint: $(sed -E 's#^https?://##' <<< "$endpoint")
etcd-s3-region: $(setting region)
etcd-s3-bucket: $(setting bucket)
etcd-s3-folder: etcd
etcd-s3-retention: 14
etcd-s3-access-key: $(secret secrets backups AWS_ACCESS_KEY_ID)
etcd-s3-secret-key: $(secret secrets backups AWS_SECRET_ACCESS_KEY)"
  [[ "$endpoint" != http://* ]] || config+="
etcd-s3-insecure: true"
fi
# These two only matter until the server is a member.
if [ -e "$member" ] && [ -e /etc/rancher/k3s/config.yaml ]; then
  config+="
$(grep -E '^(cluster-init|server): ' /etc/rancher/k3s/config.yaml)"
elif [ -n "$first" ]; then
  config+="
server: https://$join:6443"
else
  config+="
cluster-init: true"
fi
restart=
put 600 /etc/rancher/k3s/config.yaml <<< "$config" && restart=yes
# Our images are private. Every container on this server may use this login.
registries=/etc/rancher/k3s/registries.yaml
login=$(secret server registry)
if [ "$(jq -r .token <<< "$login")" != "" ]; then
  put 600 "$registries" < <(jq '{configs: {"ghcr.io": {auth: {username, password: .token}}}}' <<< "$login") && restart=yes
else
  echo "! The secrets have no login for the registry (server: registry), so private images can't be downloaded."
  if [ -e "$registries" ]; then rm "$registries"; changed "$registries"; restart=yes; fi
fi

before=$changes
download "$K3S" "$K3S_SUM" /usr/local/bin/k3s "https://github.com/k3s-io/k3s/releases/download/${K3S/+/%2B}/k3s" cat
[ "$changes" = "$before" ] || restart=yes
if [ ! -e /etc/systemd/system/k3s.service ]; then
  curl -sSfL --retry 3 --output /tmp/k3s-install.sh "https://raw.githubusercontent.com/k3s-io/k3s/${K3S/+/%2B}/install.sh"
  sha256sum --check --quiet <<< "$K3S_INSTALL_SUM  /tmp/k3s-install.sh" || fail "The installer of k3s isn't the file it should be."
  INSTALL_K3S_SKIP_DOWNLOAD=true INSTALL_K3S_SKIP_START=true sh /tmp/k3s-install.sh server > /dev/null 2>&1
  rm /tmp/k3s-install.sh
  changed "service k3s"
fi
if [ -n "$restart" ] && systemctl is-active --quiet k3s; then
  echo "  Restarting the cluster's program on this server. Containers keep running."
  systemctl restart k3s
fi
systemctl is-active --quiet k3s || systemctl start k3s

export KUBECONFIG=/etc/rancher/k3s/k3s.yaml
for _ in $(seq 60); do
  ! kubectl get node "$name" > /dev/null 2>&1 || break
  sleep 3
done
kubectl wait "node/$name" --for condition=Ready --timeout 5m > /dev/null
for namespace in shortas monitoring; do
  kubectl get namespace "$namespace" > /dev/null 2>&1 || { kubectl create namespace "$namespace" > /dev/null && changed "namespace $namespace"; }
done

# The cluster's DNS on every server, or no service would find another after a loss.
nodes=$(kubectl get nodes --no-headers | wc -l)
for _ in $(seq 60); do ! kubectl --namespace kube-system get deployment coredns > /dev/null 2>&1 || break; sleep 2; done
if [ "$(kubectl --namespace kube-system get deployment coredns --output 'jsonpath={.spec.replicas}')" != "$nodes" ]; then
  kubectl --namespace kube-system scale deployment coredns --replicas="$nodes" > /dev/null
  changed "copies of the cluster's DNS: $nodes"
fi

echo "Releases"
"$cluster/release/install.sh" "$environment" > /dev/null

if [ "$changes" = 0 ]; then echo "✓ Nothing had to be changed on $name."; else echo "✓ $name is ready, after $changes changes."; fi
[ ! -e /var/run/reboot-required ] || echo "! An update waits for a restart of this server. See \"Restarting a server\" in the runbook."
[ "$nodes" != 2 ] || echo "! The cluster has two servers now. Losing either one stops it, so add the third right away."
