#!/usr/bin/env bash
# Rehearses the cluster on cloud servers that are paid by the hour, from your own
# computer. Nothing of it can reach another environment. In this order:
#
#   rehearse.sh prepare          checks keys and programs, makes up secrets, and
#                                shows what can be rented. Costs nothing
#   rehearse.sh rent <type>      rents one server, two load balancers and storage.
#                                FROM HERE ON IT COSTS MONEY, until destroy
#   rehearse.sh install          sets up the server and everything on it
#   rehearse.sh check            signs up, creates a link, opens it, scans ports
#   rehearse.sh backups          makes every backup, and restores PostgreSQL
#   rehearse.sh grow             adds two servers while links are being opened
#   rehearse.sh lose <server>    switches one off while links are being opened
#   rehearse.sh destroy          deletes everything and checks that nothing is left
#
# Settings are in ~/.config/shortas/rehearsal.env: see README.md.
# Needs ssh, curl, jq, aws, sops, age, terraform, node, nmap and Chromium.
set -euo pipefail

usage() { sed -n '2,/^set -euo/{/^set/d;s/^# \{0,1\}//p}' "$0" >&2; exit 2; }
fail() { echo "✗ $*" >&2; exit 1; }
step() { printf '\n== %s\n' "$*"; }

cd "$(dirname "${BASH_SOURCE[0]}")/.."
environment=rehearsal name=shortas-rehearsal location=hel1 backup_location=fsn1
folder="environments/$environment"
private="$HOME/.config/shortas" # never in the repository
work="$private/rehearsal"       # what the steps tell each other
umask 077
export SOPS_AGE_KEY_FILE="$work/age.key"
servers="$folder/servers.tfvars.json"
here=infra/hetzner-cluster

settings() {
  local file="$private/rehearsal.env" key
  [ -s "$file" ] || fail "$file is missing. See rehearsal/README.md."
  chmod 600 "$file"
  set -a
  # shellcheck disable=SC1090
  . "$file"
  set +a
  for key in BACKUPS_ACCESS_KEY BACKUPS_SECRET_KEY STORAGE_ACCESS_KEY STORAGE_SECRET_KEY HCLOUD_TOKEN REGISTRY_USERNAME REGISTRY_TOKEN; do
    [ -n "${!key:-}" ] || fail "$key is missing in $file."
  done
}
hetzner() { # path, more arguments of curl
  curl --silent --show-error --fail-with-body --max-time 30 --header @<(echo "Authorization: Bearer $HCLOUD_TOKEN") "https://api.hetzner.cloud/v1/$1" "${@:2}"
}
# The storage of the backups' project, where Terraform's state is, too.
backup_storage() {
  AWS_ACCESS_KEY_ID="$BACKUPS_ACCESS_KEY" AWS_SECRET_ACCESS_KEY="$BACKUPS_SECRET_KEY" AWS_DEFAULT_REGION="$backup_location" \
    aws --endpoint-url "https://$backup_location.your-objectstorage.com" "$@"
}
commit() { cat "$work/commit"; }
address() { jq -er --arg name "$1" '.servers[$name]' "$servers" || fail "There is no server $1."; }
all_servers() { jq -r '.servers | keys_unsorted | sort_by({"one": 1, "two": 2, "three": 3}[.])[]' "$servers"; }
balancer() { jq -er --arg entry "$1" '.[$entry].ipv4' "$work/addresses.json"; }
on() { # server, command
  ssh -i "$work/ssh" -o IdentitiesOnly=yes -o UserKnownHostsFile="$work/known_hosts" -o StrictHostKeyChecking=accept-new \
    -o ConnectTimeout=10 -o ServerAliveInterval=15 -o LogLevel=ERROR "root@$(address "$1")" "${@:2}"
}
# A script from standard input, in the folder of the cluster's files
run_on() { on "$1" "cd /opt/shortas/$here && export KUBECONFIG=/etc/rancher/k3s/k3s.yaml && bash -euo pipefail -s -- ${*:2}"; }
# Any server that answers. The one that is switched off doesn't.
main() {
  local server
  for server in $(all_servers); do ! on "$server" true 2> /dev/null || { echo "$server"; return; }; done
  fail "No server answers."
}
until_true() { # description, seconds, command
  local end=$((SECONDS + $2))
  until "${@:3}" 2> /dev/null; do
    [ "$SECONDS" -lt "$end" ] || fail "Timed out: $1"
    sleep 3
  done
}

send_files() { # server
  git -C ../.. ls-files -z -co --exclude-standard infra/hetzner-cluster redirect \
    | tar -C ../.. --null --files-from - --ignore-failed-read -czf - \
      "$here/$folder/secrets.json" "$here/$folder/.sops.yaml" 2> /dev/null \
    | on "$1" 'rm -rf /opt/shortas && mkdir -p /opt/shortas && tar -xzf - -C /opt/shortas --no-same-owner'
  on "$1" 'umask 077; mkdir -p /etc/shortas; cat > /etc/shortas/age.key' < "$SOPS_AGE_KEY_FILE"
  jq --slurpfile balancers "$work/sources.json" '{servers, loadBalancers: $balancers[0], mirrored: false}' "$servers" \
    | on "$1" 'umask 077; cat > /etc/shortas/servers.json'
}
set_up() { # server, server to join
  # shellcheck disable=SC2029
  on "$1" "/opt/shortas/$here/server/setup.sh $environment $*" || fail "The setup of $1 failed."
}
rent_servers() { # names as JSON
  ./terraform.sh "$environment" servers apply -input=false -auto-approve \
    -var "names=$1" -var "server_type=$(cat "$work/type")" -var "public_key=$(cat "$work/ssh.pub")" | grep -E '^(Apply|Error)|: Creation complete' || true
  ./terraform.sh "$environment" servers output -json servers | jq '{servers: .}' > "$work/servers.new"
  [ "$(jq '.servers | length' "$work/servers.new")" = "$(jq length <<< "$1")" ] || fail "Not all servers could be rented. Look at Terraform's message, and run destroy if you stop here."
  mv "$work/servers.new" "$servers"
}
apply_platform() {
  ./terraform.sh "$environment" platform apply -input=false -auto-approve | grep -E '^(Apply|Error)|: Creation complete' || true
  ./terraform.sh "$environment" platform output -json addresses > "$work/addresses.json"
  jq -e 'has("links") and has("names")' "$work/addresses.json" > /dev/null || fail "The load balancers weren't created."
}
# Opens the link all the time and notes what was answered.
start_load() {
  [ -s "$work/link.json" ] || fail "Run check first: it creates the link."
  before=$(stored)
  node rehearsal/load.mjs "$(balancer links)" "$(jq -r .host "$work/link.json")" "$(jq -r .path "$work/link.json")" > "$work/load.txt" &
  load=$!
  trap 'kill "$load" 2> /dev/null || true' EXIT
}
stored() {
  local route
  route=$(jq -r .route "$work/link.json")
  run_on "$(main)" "$route" <<< 'for pod in $(kubectl -n shortas get pods -l app=clickhouse --field-selector status.phase=Running -o name); do
    kubectl -n shortas exec "$pod" -- clickhouse-client -q "select count() from shortas.click_stream where route_id = '"'"'$1'"'"'" 2> /dev/null && exit; done; echo 0'
}
stop_load() {
  local answered now=0
  kill -TERM "$load"
  wait "$load" || true
  trap - EXIT
  cat "$work/load.txt"
  answered=$(sed -nE 's/^answered: ([0-9]+).*/\1/p' "$work/load.txt")
  for _ in $(seq 40); do
    now=$(($(stored) - before))
    [ "$now" -lt "$answered" ] || break
    sleep 3
  done
  echo "Clicks: $answered links were answered, $now clicks are stored."
}
alerts() { run_on "$(main)" <<< 'kubectl -n monitoring exec prometheus-0 -- wget -qO- localhost:9090/api/v1/alerts 2> /dev/null || kubectl -n monitoring exec prometheus-1 -- wget -qO- localhost:9090/api/v1/alerts' \
  | jq -r '.data.alerts[] | select(.labels.alertname != "SignOfLife") | "  \(.state): \(.labels.alertname): \(.annotations.summary)"' | sort -u; }
# What one and three servers have in common
databases() { # server, more arguments of helm
  # shellcheck disable=SC2016
  run_on "$1" "$(commit)" "${@:2}" <<< 'commit=$1; shift
    helm upgrade --install databases databases -n shortas -f environments/rehearsal/databases.yaml \
      --set "backups.image=ghcr.io/shortas-tech/shortas/cluster-setup:$commit" "$@" --wait --timeout 15m 2>&1 | grep -E "^STATUS|Error"
    # Both say that they are ready until they have noticed the change.
    complete() { kubectl -n shortas get cluster.postgresql.cnpg.io/postgres perconaservermongodb/mongodb -o json | jq -e "
      (.items[0] | .status.readyInstances == .spec.instances) and
      (.items[1] | .status.state == \"ready\" and .status.replsets.rs0.ready == .spec.replsets[0].size)" > /dev/null; }
    for _ in $(seq 300); do ! complete || exit 0; sleep 3; done
    echo "PostgreSQL or MongoDB isn'"'"'t complete after 15 minutes"; exit 1'
}
services() {
  # shellcheck disable=SC2016
  run_on "$1" "$(commit)" "${@:2}" <<< 'commit=$1; shift
    helm upgrade --install services services -n shortas "$@" -f environments/rehearsal/services.yaml --set "image.tag=$commit" --wait --timeout 15m 2>&1 | grep -E "^STATUS|Error"'
}
monitoring() {
  # shellcheck disable=SC2016
  run_on "$@" <<< 'helm upgrade --install monitoring monitoring -n monitoring "$@" -f environments/rehearsal/monitoring.yaml --wait --timeout 10m 2>&1 | grep -E "^STATUS|Error"'
}

[[ "${1:-}" =~ ^(prepare|rent|install|check|backups|grow|lose|destroy)$ ]] || usage
mkdir -p "$work"
case "$1" in
  prepare)
    for program in ssh curl jq aws sops age-keygen terraform node nmap; do command -v "$program" > /dev/null || fail "$program is not installed."; done
    settings
    [ -e "$work/ssh" ] || ssh-keygen -q -t ed25519 -N '' -C "$name" -f "$work/ssh"

    step "Images"
    git fetch --quiet origin main
    git rev-parse origin/main > "$work/commit"
    refused=() missing=()
    for image in $(sed -n 's/^  \([a-z-]*\): { copies.*/\1/p' services/values.yaml) keycloak cluster-setup; do
      [ "$image" != safe-browsing ] || continue # not ours, and not part of the rehearsal
      token=$(curl -s --config <(jq -nr '"user = \("\(env.REGISTRY_USERNAME):\(env.REGISTRY_TOKEN)" | tojson)"') "https://ghcr.io/token?scope=repository:shortas-tech/shortas/$image:pull" | jq -r '.token // empty')
      code=$(curl -s -o /dev/null -w '%{http_code}' -H "Authorization: Bearer $token" \
        -H 'Accept: application/vnd.oci.image.index.v1+json, application/vnd.oci.image.manifest.v1+json, application/vnd.docker.distribution.manifest.v2+json' \
        "https://ghcr.io/v2/shortas-tech/shortas/$image/manifests/$(commit)")
      case "$code" in 200) ;; 404) missing+=("$image") ;; *) refused+=("$image") ;; esac
    done
    [ ${#refused[@]} = 0 ] || fail "REGISTRY_TOKEN isn't allowed to download these: ${refused[*]}"
    [ ${#missing[@]} = 0 ] || fail "Not published yet for $(commit): ${missing[*]}. Wait for the workflow on main."
    echo "✓ All images of $(commit) can be downloaded"

    step "Keys"
    hetzner servers > /dev/null || fail "The API token isn't accepted."
    [ "$(hetzner servers | jq '[.servers[] | select(.labels.environment != "'$name'")] | length')" = 0 ] || fail "The project of this token contains other servers. A rehearsal needs a project of its own."
    backup_storage s3api list-buckets > /dev/null || fail "The key for the backups' project isn't accepted."
    AWS_ACCESS_KEY_ID="$STORAGE_ACCESS_KEY" AWS_SECRET_ACCESS_KEY="$STORAGE_SECRET_KEY" AWS_DEFAULT_REGION="$location" \
      aws --endpoint-url "https://$location.your-objectstorage.com" s3api list-buckets > "$work/buckets.json" || fail "The key for the rehearsal's project isn't accepted."
    [ "$(jq '[.Buckets[]?.Name | select(startswith("'$name'-") | not)] | length' "$work/buckets.json")" = 0 ] || fail "The project of STORAGE_ACCESS_KEY contains other buckets. A rehearsal needs a project of its own."
    echo "✓ They work, and the project contains nothing else"

    step "Secrets"
    if [ ! -e "$folder/secrets.json" ]; then
      rm -f "$SOPS_AGE_KEY_FILE"
      ./secrets.sh create "$environment" > /dev/null
    fi
    fill() { (cd "$folder" && jq -Rc . | sops set --value-stdin secrets.json "$1"); }
    fill '["secrets"]["object-storage"]["access-key"]' <<< "$STORAGE_ACCESS_KEY"
    fill '["secrets"]["object-storage"]["secret-key"]' <<< "$STORAGE_SECRET_KEY"
    fill '["secrets"]["backups"]["AWS_ACCESS_KEY_ID"]' <<< "$BACKUPS_ACCESS_KEY"
    fill '["secrets"]["backups"]["AWS_SECRET_ACCESS_KEY"]' <<< "$BACKUPS_SECRET_KEY"
    fill '["secrets"]["monitoring"]["hcloud-token"]' <<< "$HCLOUD_TOKEN"
    fill '["server"]["registry"]["username"]' <<< "$REGISTRY_USERNAME"
    fill '["server"]["registry"]["token"]' <<< "$REGISTRY_TOKEN"
    ./secrets.sh check

    step "Servers that can be rented in $location now, net per hour"
    hetzner 'server_types?per_page=50' | jq -r --arg location "$location" '.server_types[]
      | select(.architecture == "x86" and .memory >= 16 and .memory <= 64 and .cores >= 4)
      | . as $type | .locations[] | select(.name == $location and .available)
      | ($type.prices[] | select(.location == $location).price_hourly.net | tonumber) as $price
      | "\($price) \($type.name) \($type.cores) \($type.memory)"' | sort -n \
      | awk '{ printf "  %-8s %2d processors %3d GB  € %.4f, three € %.4f\n", $2, $3, $4, $1, 3 * $1; n++ } END { if (!n) print "  None. Try again later, or another location: see README.md." }'
    ;;

  rent)
    settings
    type="${2:-}"
    [ -n "$type" ] || usage
    [ -s "$folder/secrets.json" ] || fail "Run prepare first."
    price=$(hetzner "server_types?name=$type" | jq -er --arg l "$location" '.server_types[0].prices[] | select(.location == $l).price_hourly.net | tonumber') || fail "There is no type $type in $location."
    balancers=$(hetzner "load_balancer_types?name=lb11" | jq -er --arg l "$location" '.load_balancer_types[0].prices[] | select(.location == $l).price_hourly.net | tonumber')
    awk -v s="$price" -v b="$balancers" 'BEGIN { printf "Net per hour: € %.3f now, € %.3f with three servers, and about € 0.01 for storage.\nEverything is billed until destroy, also servers that are switched off.\n", s + 2 * b, 3 * s + 2 * b }'
    read -r -p "Type the type of the server to rent it: " answer
    [ "$answer" = "$type" ] || fail "Nothing was rented."
    echo "$type" > "$work/type"
    date +%s > "$work/rented"
    backup_storage s3api head-bucket --bucket "$name-state" 2> /dev/null || backup_storage s3api create-bucket --bucket "$name-state" > /dev/null
    ./terraform.sh "$environment" backups apply -input=false -auto-approve | grep -E '^(Apply|Error)'
    rent_servers '["one"]'
    apply_platform
    echo "✓ Rented. Go on with: rehearse.sh install"
    ;;

  install)
    step "Wait for the server"
    until_true "one doesn't accept SSH" 180 on one true
    step "Where the load balancers connect from"
    # Seen before the firewall, so this also shows what it would refuse.
    on one 'command -v tcpdump > /dev/null || { apt-get update -qq && DEBIAN_FRONTEND=noninteractive apt-get install -qq -y tcpdump > /dev/null; }
      timeout 20 tcpdump -nn -i any "tcp[tcpflags] & (tcp-syn|tcp-ack) == tcp-syn and dst port 10256" 2> /dev/null || true' \
      | grep -oE 'IP [0-9.]+ >' | sed -E 's/IP (([0-9]+\.){3}[0-9]+)\.[0-9]+ >/\1/' | sort | uniq -c | awk '$1 >= 3 { print $2 }' | jq -R . | jq -s . > "$work/sources.json"
    known=$(jq -c '[.[].ipv4] | sort' "$work/addresses.json")
    echo "  public addresses: $known, seen: $(jq -c sort "$work/sources.json")"
    if [ "$(jq length "$work/sources.json")" = 0 ]; then
      echo "! No check was seen. The public addresses are used."
      echo "$known" > "$work/sources.json"
    elif [ "$(jq -c sort "$work/sources.json")" != "$known" ]; then
      echo "! They aren't the public ones. README.md has to say so. The seen ones are used."
    fi
    SECONDS=0
    step "Server"
    send_files one
    set_up one
    step "Operators and secrets"
    run_on one <<< './operators.sh > /tmp/operators.log 2>&1 || { tail -5 /tmp/operators.log; exit 1; }
      ./secrets.sh apply rehearsal > /dev/null
      kubectl -n shortas apply -f development/mail.yaml > /dev/null'
    step "Databases"
    databases one
    step "Monitoring"
    monitoring one
    step "Services"
    services one
    echo "✓ Everything runs after $((SECONDS / 60)) minutes"
    ;;

  check)
    step "Load balancers"
    ok() { [ "$(curl -sk -o /dev/null -m 5 -w '%{http_code}' --connect-to "::$(balancer names):" https://api.rehearsal.test/health/live)" = 200 ]; }
    until_true "The API doesn't answer through the load balancer. Compare /etc/shortas/servers.json with the addresses above" 120 ok
    echo "✓ The API answers through the load balancer"
    step "Sign up and create a link"
    server=$(main)
    on "$server" -L 127.0.0.1:18025:127.0.0.1:18025 'KUBECONFIG=/etc/rancher/k3s/k3s.yaml timeout 180 kubectl -n shortas port-forward svc/mail 18025:8025' > /dev/null 2>&1 &
    tunnel=$!
    trap 'kill "$tunnel" 2> /dev/null || true' EXIT
    sleep 3
    (umask 077 && node rehearsal/sign-up.mjs "$(balancer names)" "$work") || fail "See $work/failed.png"
    api() { curl -sk --fail-with-body -m 15 --connect-to "::$(balancer names):" -H @"$work/authorization" -H 'Content-Type: application/json' "https://api.rehearsal.test/api/v1/$1" "${@:2}"; }
    workspace=$(api workspaces -d '{"name":"Rehearsal"}' | jq -er .id)
    domain=$(api domains/shared | jq -er '.[0].id')
    path="r$(date +%s)"
    route=$(api "workspaces/$workspace/routes" -d "{\"domain_id\":\"$domain\",\"link\":\"$path\",\"dest\":\"https://example.com/\"}" | jq -er .id)
    jq -n --arg host go.rehearsal.test --arg path "$path" --arg route "$route" '{$host, $path, $route}' > "$work/link.json"
    link() { [ "$(curl -s -o /dev/null -m 5 -w '%{http_code}' --connect-to "::$(balancer links):" "http://go.rehearsal.test/$path")" = 307 ]; }
    until_true "The link doesn't work" 30 link
    echo "✓ The link works"
    mine=$(curl -s -4 -m 10 https://api.ipify.org || true)
    seen() { run_on "$server" "$route" <<< 'kubectl -n shortas exec clickhouse-0 -- clickhouse-client -q "select ip from shortas.click_stream where route_id = '"'"'$1'"'"' limit 1"'; }
    arrived() { [ -n "$(seen)" ]; }
    until_true "The click isn't stored" 60 arrived
    if [ "$(seen)" = "$mine" ]; then echo "✓ The click is stored with your address"; else echo "! The click is stored, but not with your address. The PROXY header doesn't arrive."; fi
    step "Ports that are open to everyone: only 22 is right"
    for server in $(all_servers); do echo "  $server: $(nmap -Pn -n -p- --min-rate 3000 --max-retries 2 -oG - "$(address "$server")" | grep -oE '[0-9]+/open' | tr '\n' ' ')"; done
    step "Alerts"
    alerts
    ;;

  backups)
    step "Make every backup"
    # shellcheck disable=SC2016
    run_on "$(main)" <<'REMOTE'
k() { kubectl -n shortas "$@"; }
now=$(date +%s)
sql() { k exec "$1" -c postgres -- psql shortas -tAc "$2"; }
main=$(k get cluster.postgresql.cnpg.io postgres -o 'jsonpath={.status.currentPrimary}')
sql "$main" checkpoint > /dev/null # the backup would wait minutes for it
k get cluster.postgresql.cnpg.io postgres -o json | jq --arg n "rehearsal-$now" '{apiVersion, kind: "Backup", metadata: {name: $n}, spec: {cluster: {name: "postgres"}, method: "plugin", pluginConfiguration: {name: "barman-cloud.cloudnative-pg.io"}}}' | k apply -f - > /dev/null
k get perconaservermongodb mongodb -o json | jq --arg n "rehearsal-$now" '{apiVersion, kind: "PerconaServerMongoDBBackup", metadata: {name: $n}, spec: {clusterName: "mongodb", storageName: "backups"}}' | k apply -f - > /dev/null
k create job "clickhouse-$now" --from=cronjob/backup-clickhouse > /dev/null
k create job "images-$now" --from=cronjob/backup-images > /dev/null
k3s etcd-snapshot save 2>&1 | tail -1 | sed 's/.*msg=/  /'
k wait "job/clickhouse-$now" "job/images-$now" --for condition=Complete --timeout 5m
k wait "backup.postgresql.cnpg.io/rehearsal-$now" --for 'jsonpath={.status.phase}=completed' --timeout 10m
k wait "perconaservermongodbbackup/rehearsal-$now" --for 'jsonpath={.status.state}=ready' --timeout 5m
k rollout restart deployment/backups-watch > /dev/null
k rollout status deployment/backups-watch --timeout 2m > /dev/null
sleep 20
echo; echo "What is in the bucket, by age in minutes:"
k exec deploy/backups-watch -- cat /tmp/www/metrics | awk -v now="$(date +%s)" '/newest/ { split($1, a, "\""); printf "  %-16s %s\n", a[2], ($2 == 0 ? "MISSING" : int((now - $2) / 60)) }'
echo; echo "Restore PostgreSQL next to the running one"
links=$(sql "$main" 'select count(*) from routes')
./restore.sh postgres beside > /dev/null
echo "  links: $links, restored: $(sql postgres-restored-1 'select count(*) from routes')"
k delete cluster.postgresql.cnpg.io postgres-restored > /dev/null
REMOTE
    ;;

  grow)
    settings
    [ "$(all_servers | wc -l)" = 1 ] || [ -n "${AGAIN:-}" ] || fail "There are three servers already. To go on after a failure, set AGAIN=1."
    [ -n "${STAND_INS:-}" ] || rent_servers '["one", "two", "three"]'
    start_load
    SECONDS=0
    step "Servers"
    for server in two three; do until_true "$server doesn't accept SSH" 180 on "$server" true; done
    for server in one two three; do send_files "$server"; done
    set_up one | grep ✓
    set_up two one | grep ✓
    set_up three one | grep ✓
    set_up one | grep ✓
    [ -n "${STAND_INS:-}" ] || apply_platform
    step "Operators"
    run_on one <<< './operators.sh 2 > /tmp/operators.log 2>&1 || { tail -5 /tmp/operators.log; exit 1; }'
    step "PostgreSQL and MongoDB"
    databases one --set postgres.copies=3
    databases one --set postgres.copies=3,postgres.confirmOnSecondCopy=true,mongodb.copies=3
    step "RabbitMQ, NATS and Keeper"
    for app in rabbitmq nats keeper; do for member in 2 1; do run_on one "$app" "$member" <<< './move-member.sh "$1" "$2"' | tail -1; done; done
    step "ClickHouse"
    databases one --values databases/three-servers.yaml
    step "Services and monitoring"
    services one --values services/three-servers.yaml
    monitoring one --values monitoring/three-servers.yaml
    echo "✓ Three servers after $((SECONDS / 60)) minutes"
    step "Was anything lost?"
    stop_load
    run_on one <<< 'kubectl get pods -A -o json | jq -r "[.items[] | select(.status.phase == \"Running\") | .spec.nodeName] | group_by(.)[] | \"  \(.[0]): \(length) containers\""'
    ;;

  lose)
    settings
    lost="${2:-}"
    [ -n "$lost" ] || usage
    [ "$(all_servers | wc -l)" = 3 ] || fail "With one server everything would be off. Run grow first."
    power() { # on or off
      if [ -n "${STAND_INS:-}" ]; then "$STAND_INS" "$1" "$lost"; return; fi
      hetzner "servers/$(hetzner "servers?name=$name-$lost" | jq -er '.servers[0].id')/actions/power$1" --request POST > /dev/null
    }
    start_load
    sleep 20
    step "Switch $lost off"
    power off
    off=$SECONDS
    writes() { run_on "$server" <<< 'kubectl -n shortas exec "$(kubectl -n shortas get cluster.postgresql.cnpg.io postgres -o "jsonpath={.status.currentPrimary}")" -c postgres -- psql shortas -qtAc "begin; create table rehearsal(i int); rollback" > /dev/null 2>&1'; }
    server=$(main)
    sleep 5
    until_true "PostgreSQL doesn't accept changes" 600 writes
    echo "  PostgreSQL accepts changes after $((SECONDS - off)) s"
    ok() { [ "$(curl -sk -o /dev/null -m 5 -w '%{http_code}' --connect-to "::$(balancer names):" https://api.rehearsal.test/health/ready)" = 200 ]; }
    until_true "The API isn't ready" 600 ok
    echo "  The API is ready after $((SECONDS - off)) s"
    [ $((SECONDS - off)) -ge 270 ] || sleep $((270 - SECONDS + off))
    step "Alerts while it is off"
    alerts
    step "Switch it on again"
    power on
    until_true "$lost doesn't come back" 300 on "$lost" true
    whole() { run_on "$server" <<< '[ "$(kubectl get nodes --no-headers | grep -c " Ready ")" = 3 ] && [ -z "$(kubectl -n shortas get deployments,statefulsets -o json | jq -r ".items[] | select((.status.readyReplicas // 0) < .spec.replicas).metadata.name")" ] && [ "$(kubectl -n shortas get cluster.postgresql.cnpg.io postgres -o "jsonpath={.status.readyInstances}")" = 3 ]'; }
    on_again=$SECONDS
    until_true "Not everything is complete again" 900 whole
    echo "✓ Everything is complete again $((SECONDS - on_again)) s after it was back"
    step "Was anything lost?"
    stop_load
    echo "Clicks that the lost copies of Click Router still held are gone. That is accepted."
    ;;

  destroy)
    settings
    if backup_storage s3api head-bucket --bucket "$name-state" 2> /dev/null; then
      [ -e "$servers" ] || echo '{"servers": {"one": "192.0.2.1"}}' > "$servers"
      ./terraform.sh "$environment" platform destroy -input=false -auto-approve | grep -E '^(Destroy|Error)' || true
      ./terraform.sh "$environment" servers destroy -input=false -auto-approve -var 'names=["one"]' -var server_type=any -var public_key=any | grep -E '^(Destroy|Error)' || true
      ./terraform.sh "$environment" backups destroy -input=false -auto-approve | grep -E '^(Destroy|Error)' || true
    fi
    step "What is left"
    left=$(for kind in servers load_balancers volumes primary_ips ssh_keys networks floating_ips; do hetzner "$kind" | jq -r --arg kind "$kind" '.[$kind][] | "  \($kind): \(.name // .id)"'; done)
    buckets=$({ backup_storage s3api list-buckets
      AWS_ACCESS_KEY_ID="$STORAGE_ACCESS_KEY" AWS_SECRET_ACCESS_KEY="$STORAGE_SECRET_KEY" AWS_DEFAULT_REGION="$location" \
        aws --endpoint-url "https://$location.your-objectstorage.com" s3api list-buckets; } | jq -r --arg name "$name-state" '.Buckets[]?.Name | select(. != $name) | "  bucket: \(.)"')
    [ -z "$left$buckets" ] || { printf '%s\n%s\n' "$left" "$buckets"; fail "These still cost money. Run destroy again, or delete them in Hetzner's Console."; }
    # Last, because without the state Terraform knows nothing any more.
    ! backup_storage s3api head-bucket --bucket "$name-state" 2> /dev/null || backup_storage s3 rb --force "s3://$name-state" > /dev/null
    [ ! -s "$work/rented" ] || echo "It was rented for $((($(date +%s) - $(cat "$work/rented")) / 3600 + 1)) hours."
    rm -rf "$work" "$folder/secrets.json" "$folder/.sops.yaml" "$servers"
    echo "✓ Nothing is left. Delete the two projects with their keys in Hetzner's Console, and $private/rehearsal.env."
    ;;
esac
