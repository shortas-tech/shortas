#!/usr/bin/env bash
# The secrets of an environment, encrypted in environments/<environment>/secrets.json.
#
#   secrets.sh create <environment>   makes up new ones, and the key that decrypts them
#   secrets.sh edit <environment>     opens them in an editor, and encrypts them again
#   secrets.sh apply <environment>    stores them in the cluster
#   secrets.sh value <environment> <path...>   prints one of them, for server/setup.sh
#   secrets.sh check                  refuses files that aren't encrypted. Needs no key
#
# The key is $SOPS_AGE_KEY_FILE. Without that it is /etc/shortas/age.key on a
# server, and ~/.config/shortas/<environment>.key elsewhere.
# Needs sops and jq, and kubectl for apply.
#
# The secret "monitoring" goes to the namespace of that name, all others to
# "shortas". "server" holds what servers need before there is a cluster.
set -euo pipefail

usage() { sed -n '2,/^set -euo/{/^set/d;s/^# \{0,1\}//p}' "$0" >&2; exit 2; }
fail() { echo "✗ $*" >&2; exit 1; }

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
command="${1:-}" environment="${2:-}" namespace=shortas

# Lists what is wrong with the file, without decrypting it. Names are readable
# in it, values are not. Empty values are still to be filled in.
problems() {
  local file="$1" rules recipients
  jq -e . "$file" > /dev/null 2>&1 || { echo "is not JSON"; return; }
  jq -r '
    (paths(strings) as $p | select($p[0] != "sops") | select(getpath($p) | . != "" and (startswith("ENC[AES256_GCM,") | not)) | "\($p | join(".")) is not encrypted"),
    (paths(numbers, booleans) as $p | select($p[0] != "sops") | "\($p | join(".")) is not encrypted"),
    (if (.sops.mac // "" | startswith("ENC[AES256_GCM,")) then empty else "has no signature of SOPS" end)' "$file"
  rules="$(dirname "$file")/.sops.yaml"
  recipients=$(grep -oE 'age1[0-9a-z]+' "$rules" 2> /dev/null | sort -u) || true
  [ "$recipients" = "$(jq -r '.sops.age[]?.recipient' "$file" | sort -u)" ] || echo "can be decrypted with other keys than those in .sops.yaml"
}

if [ "$command" = check ]; then
  bad=0
  while IFS= read -r file; do
    if found=$(problems "$file") && [ -z "$found" ]; then echo "✓ ${file#"$here"/}"; continue; fi
    while IFS= read -r line; do echo "✗ ${file#"$here"/}: $line" >&2; done <<< "$found"
    bad=1
  done < <(find "$here/environments" -name '*secret*' -type f)
  # Secrets written elsewhere: private keys, and objects for Kubernetes with values.
  root=$(git -C "$here" rev-parse --show-toplevel)
  if git -C "$root" grep --untracked -lE 'AGE-SECRET-KEY-(PQ-)?1[0-9A-Z]{50,}' >&2 \
    || git -C "$root" grep --untracked -lE 'BEGIN [A-Z ]*PRIVATE KEY' -- infra/hetzner-cluster >&2; then
    echo "✗ These files contain a private key." >&2
    bad=1
  fi
  if git -C "$root" grep --untracked -lE --all-match -e '^kind: Secret$' -e '^(data|stringData):' -- infra/hetzner-cluster >&2; then
    echo "✗ These files contain a Secret. It belongs in environments/<environment>/secrets.json." >&2
    bad=1
  fi
  exit "$bad"
fi

[[ "$environment" =~ ^[a-z][a-z0-9-]*$ ]] || usage
folder="$here/environments/$environment"
file="$folder/secrets.json"
key="${SOPS_AGE_KEY_FILE:-/etc/shortas/age.key}"
[ -n "${SOPS_AGE_KEY_FILE:-}" ] || [ -e "$key" ] || key="$HOME/.config/shortas/$environment.key"
export SOPS_AGE_KEY_FILE="$key"

random() { head -c 200 /dev/urandom | sha256sum | cut -c 1-"${1:-40}"; }

case "$command" in
  create)
    [ ! -e "$file" ] || fail "$file exists. Use edit."
    [ ! -e "$key" ] || fail "$key exists. Every environment has its own key."
    mkdir -p "$folder" "$(dirname "$key")"
    (umask 077 && age-keygen -o "$key" 2> /dev/null)
    recipient=$(age-keygen -y "$key")
    printf '# Who can decrypt the secrets of this environment. See "Secrets" in ../../README.md.\ncreation_rules:\n  - age: %s\n' "$recipient" > "$folder/.sops.yaml"

    # MongoDB's operator would make up its own two otherwise, and the files of
    # the database can't be read without the second.
    system_users=$(for user in backup databaseAdmin clusterAdmin clusterMonitor userAdmin; do
      name=$(sed 's/[A-Z]/_&/' <<< "$user" | tr '[:lower:]' '[:upper:]')
      jq -n --arg name "$name" --arg user "$user" --arg password "$(random)" '{"MONGODB_\($name)_USER": $user, "MONGODB_\($name)_PASSWORD": $password}'
    done | jq -s add)
    jq -n --argjson system_users "$system_users" --arg encryption "$(head -c 32 /dev/urandom | base64)" '
      [inputs | rtrimstr("\n")] as $r | {secrets: {
        "postgres-shortas": {username: "shortas", password: $r[0]},
        "postgres-keycloak": {username: "keycloak", password: $r[1]},
        "mongodb-shortas": {password: $r[2]},
        "mongodb-system-users": $system_users,
        "mongodb-mongodb-encryption-key": {"encryption-key": $encryption},
        rabbitmq: {password: $r[3], "erlang-cookie": $r[4]},
        clickhouse: {password: $r[5], "cold-storage-access-key": "", "cold-storage-secret-key": ""},
        redis: {password: $r[6]},
        domains: {"txt-secret": $r[7]},
        "keycloak-admin": {username: "admin", password: $r[8], administrators: ""},
        "object-storage": {"access-key": "", "secret-key": ""},
        backups: {AWS_ACCESS_KEY_ID: "", AWS_SECRET_ACCESS_KEY: ""},
        email: {username: "", password: ""},
        "safe-browsing": {"api-key": ""},
        polar: {"access-token": "", "webhook-secret": ""},
        monitoring: {"sign-of-life-url": "", "hcloud-token": ""}
      }, server: {"cluster-token": $r[9], registry: {username: "", token: ""}}}' < <(for _ in 1 2 3 4 5 6 7 8 9 10; do jq -n --arg r "$(random)" '$r'; done) \
      | (cd "$folder" && sops encrypt --filename-override secrets.json --input-type json --output-type json /dev/stdin) > "$file.new"
    mv "$file.new" "$file"
    echo "✓ $file"
    echo "  Fill in what is empty: secrets.sh edit $environment"
    echo "✓ $key"
    echo "  Without this file the secrets are lost. Copy it now to two places that don't"
    echo "  depend on the cluster, such as a password manager and an offline disk."
    ;;

  edit)
    [ -e "$file" ] || fail "There is no $file. Use create."
    code=0
    (cd "$folder" && sops edit secrets.json) || code=$?
    [ "$code" = 0 ] || [ "$code" = 200 ] || exit "$code" # 200: nothing was changed
    [ -z "$(problems "$file")" ] || fail "$(problems "$file")"
    ;;

  apply)
    [ -e "$file" ] || fail "There is no $file."
    # Never on disk, and never in the arguments of a program.
    wanted=$(cd "$folder" && sops decrypt secrets.json | jq -c '.secrets
      # The monitoring sends emails and stores logs with the same keys as the services.
      | if .monitoring then .monitoring += {"email-password": (.email.password // ""), "storage-access-key": (.["object-storage"]["access-key"] // ""), "storage-secret-key": (.["object-storage"]["secret-key"] // "")} else . end
      | del(.clickhouse["cold-storage-access-key", "cold-storage-secret-key"] | select(. == ""))
      | map_values(map_values(@base64))')
    empty=$(jq -r 'to_entries[] | .key as $name | .value | to_entries[] | select(.value == "" and .key != "administrators") | "  \($name): \(.key)"' <<< "$wanted")
    present=$(kubectl get secrets --all-namespaces --output json | jq -c --arg namespace "$namespace" '[.items[]
      | select(.metadata.namespace == (if .metadata.name == "monitoring" then "monitoring" else $namespace end)) | {key: .metadata.name, value: (.data // {})}] | from_entries')

    # These two can't be replaced: data and customers' DNS records depend on them.
    for name in mongodb-mongodb-encryption-key domains; do
      same=$(printf '%s\n%s' "$wanted" "$present" | jq -s --arg name "$name" '(.[1][$name] // .[0][$name]) == .[0][$name]')
      [ "$same" = true ] || fail "$name in the cluster is another one, and must never change. Nothing was changed."
    done

    changed=$(printf '%s\n%s' "$wanted" "$present" | jq -s -r '.[1] as $present | .[0] | to_entries[] | select(.value != $present[.key]) | select([.value[] | select(. != "")] | length > 0) | .key')
    [ -z "$empty" ] || printf 'Still empty, fill them in if they are needed:\n%s\n' "$empty"
    [ -n "$changed" ] || { echo "The cluster has these secrets already."; exit 0; }
    jq -c --arg changed "$changed" --arg namespace "$namespace" '($changed | split("\n")) as $names | {apiVersion: "v1", kind: "List", items: [to_entries[] | select(.key | IN($names[])) | {
        apiVersion: "v1", kind: "Secret", metadata: {name: .key, namespace: (if .key == "monitoring" then "monitoring" else $namespace end)},
        type: (if .key | startswith("postgres-") then "kubernetes.io/basic-auth" else "Opaque" end), data: .value}]}' <<< "$wanted" \
      | kubectl apply --server-side --force-conflicts --field-manager secrets --filename - > /dev/null
    echo "Changed:"
    # shellcheck disable=SC2001
    sed 's/^/  /' <<< "$changed"

    # A running service keeps what it started with.
    readers=$(kubectl --namespace "$namespace" get deployments,statefulsets --output json | jq -r --arg changed "$changed" '
      ($changed | split("\n")) as $names | .items[]
      | select([.spec.template.spec | .. | objects | .secretKeyRef?.name, .secretName? | strings] | any(IN($names[])))
      | "\(.kind | ascii_downcase)/\(.metadata.name)"')
    [ -z "$readers" ] || echo "These still use the previous values:
  kubectl -n $namespace rollout restart ${readers//$'\n'/ }"
    ;;

  value)
    shift 2
    (cd "$folder" && sops decrypt --extract "$(printf '["%s"]' "$@")" secrets.json)
    ;;

  *) usage ;;
esac
