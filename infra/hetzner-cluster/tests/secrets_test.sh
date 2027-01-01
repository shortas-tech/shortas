#!/usr/bin/env bash
# Tests secrets.sh on a copy, with a stand-in for kubectl.
# Needs sops, age, helm and jq. Changes nothing outside a temporary directory.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."
T=$(mktemp -d)
trap 'rm -rf "$T"' EXIT
export T
mkdir -p "$T/bin" "$T/repo/infra/hetzner-cluster/environments"
cp secrets.sh "$T/repo/infra/hetzner-cluster/"
git -C "$T/repo" init -q
root="$T/repo/infra/hetzner-cluster"
file="$root/environments/test/secrets.json"

cat > "$T/bin/kubectl" <<'STUB'
#!/usr/bin/env bash
echo "$*" >> "$T/arguments"
case "$*" in
  *"get secrets"*) cat "$T/present.json" ;;
  *apply*) cat > "$T/applied.json"; jq -s '{items: ([.[].items[]] | group_by(.metadata.name) | map(.[-1]))}' "$T/present.json" "$T/applied.json" > "$T/next"; mv "$T/next" "$T/present.json" ;;
  *"get deployments,statefulsets"*) echo '{"items":[{"kind":"Deployment","metadata":{"name":"tracker"},"spec":{"template":{"spec":{"containers":[{"env":[{"valueFrom":{"secretKeyRef":{"name":"redis"}}}]}]}}}},{"kind":"Deployment","metadata":{"name":"landing"},"spec":{"template":{"spec":{"containers":[{"env":[]}]}}}}]}' ;;
  *) echo "unexpected: kubectl $*" >&2; exit 1 ;;
esac
STUB
chmod +x "$T/bin/kubectl"
export PATH="$T/bin:$PATH" SOPS_AGE_KEY_FILE="$T/keys/test.key"

failures=0
run() { code=0; out=$("$root/secrets.sh" "$@" 2>&1) || code=$?; }
ok() { local name="$1"; shift; if "$@"; then echo "ok    $name"; else echo "FAIL  $name"; failures=$((failures + 1)); sed 's/^/      | /' <<< "exit $code"$'\n'"$out"; fi; }
has() { grep -qF -- "$1" <<< "$out"; }
hasnt() { ! has "$1"; }
value() { (cd "$(dirname "$file")" && sops decrypt --extract "$1" secrets.json); }
change() { (cd "$(dirname "$file")" && sops set secrets.json "$1" "$2"); }

run create test
ok "secrets are created" [ "$code" = 0 ]
password=$(value '["secrets"]["redis"]["password"]')
ok "they are long" [ ${#password} -ge 40 ]
ok "and not in the output" hasnt "$password"
ok "nor readable in the file" [ -z "$(grep -F "$password" "$file")" ]
ok "only the owner can read the key" [ "$(stat -c %a "$SOPS_AGE_KEY_FILE")" = 600 ]
key=$(cat "$SOPS_AGE_KEY_FILE")
run create test
ok "existing ones aren't replaced" [ "$code" = 1 ]
ok "nor the key" [ "$(cat "$SOPS_AGE_KEY_FILE")" = "$key" ]

# Every secret that a chart reads is made up or left to be filled in.
jq -r '.secrets | to_entries[] | .key as $n | .value | keys[] | "\($n) \(.)"' "$file" | sort > "$T/created"
{
  helm template s services --set 'image.tag=0,domain=d,shortLinks.ipv4={1},certificates.email=e,objectStorage.bucket=b,email.host=h,email.from=f,billing.enabled=true,billing.pro=p,billing.agency=a'
  helm template d databases --set clickhouse.coldStorageUrl=https://example.com/b,backups.bucket=b
} 2> /dev/null | sed -nE 's/.*secretKeyRef: \{ name: ([^,]+), key: ([^ }]+) .*/\1 \2/p' | sort -u > "$T/read"
code=0 out=$(comm -13 "$T/created" "$T/read")
ok "the charts read $(wc -l < "$T/read") values, all of them known" [ -z "$out" ]

run check
ok "encrypted secrets pass the check" [ "$code" = 0 ]
cp "$file" "$T/good.json"
refused() { run check; ok "$1" [ "$code" = 1 ]; cp "$T/good.json" "$file"; }
jq '.secrets.redis.password = "plain"' "$T/good.json" > "$file"; refused "a value without encryption is refused"
jq '.secrets.new = {port: 5}' "$T/good.json" > "$file"; refused "a number, too"
jq '{secrets: {redis: {password: "plain"}}}' <<< '{}' > "$file"; refused "a file without encryption is refused"
echo 'password: plain' > "$root/environments/test/more-secrets.yaml"; refused "a file of another format is refused"
rm "$root/environments/test/more-secrets.yaml"
age-keygen 2> /dev/null > "$T/repo/notes.txt"; refused "a private key anywhere is refused"; rm "$T/repo/notes.txt"
printf 'kind: Secret\nstringData:\n  a: b\n' > "$root/x.yaml"; refused "a Secret in another file is refused"; rm "$root/x.yaml"
other=$(age-keygen 2> /dev/null | grep -o 'age1[0-9a-z]*')
(cd "$(dirname "$file")" && sops rotate --in-place --add-age "$other" secrets.json); refused "somebody else's key is refused"

echo '{"items": []}' > "$T/present.json"
run apply test
ok "they are stored in the cluster" [ "$(jq -r '.items[] | select(.metadata.name == "redis") | .data.password | @base64d' "$T/applied.json")" = "$password" ]
ok "with the type PostgreSQL's operator wants" [ "$(jq -r '.items[] | select(.metadata.name == "postgres-shortas").type' "$T/applied.json")" = kubernetes.io/basic-auth ]
ok "empty ones are named" has "safe-browsing: api-key"
ok "and not stored" [ -z "$(jq '.items[] | select(.metadata.name == "safe-browsing")' "$T/applied.json")" ]
ok "values are not in the output" hasnt "$password"
ok "nor in a program's arguments" [ -z "$(grep -F "$password" "$T/arguments")" ]
run apply test
ok "a second time changes nothing" has "has these secrets already"
change '["secrets"]["redis"]["password"]' '"another"'
run apply test
ok "only a changed one is stored again" [ "$(jq -r '[.items[].metadata.name] | join(" ")' "$T/applied.json")" = redis ]
ok "and its readers are named" has "rollout restart deployment/tracker"
ok "but no others" hasnt "landing"
change '["secrets"]["monitoring"]["hcloud-token"]' '"token"'
change '["secrets"]["email"]["password"]' '"mail"'
run apply test
ok "the monitoring's is in its own namespace" [ "$(jq -r '.items[] | "\(.metadata.namespace)/\(.metadata.name)"' "$T/applied.json" | sort | xargs)" = "monitoring/monitoring shortas/email" ]
ok "with the password for emails" [ "$(jq -r '.items[] | select(.metadata.name == "monitoring").data["email-password"] | @base64d' "$T/applied.json")" = mail ]
run value test server cluster-token
ok "a server can read the cluster's token" [ ${#out} -ge 40 ]
ok "which isn't stored in the cluster" [ -z "$(grep -F "$(printf %s "$out" | base64 -w0)" "$T/present.json")" ]
change '["server"]["registry"]["token"]' '"registry-token"'
run value test server registry
ok "and the login for the registry" [ "$(jq -r .token <<< "$out")" = registry-token ]
rm "$T/applied.json"
change '["secrets"]["domains"]["txt-secret"]' '"another"'
run apply test
ok "the secret for domains can't be replaced" [ "$code" = 1 ]
ok "and nothing else is stored then" [ ! -e "$T/applied.json" ]

[ "$failures" = 0 ] || { echo "$failures failed"; exit 1; }
echo "all passed"
