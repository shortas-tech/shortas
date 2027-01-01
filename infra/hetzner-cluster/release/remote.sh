#!/usr/bin/env bash
# GitHub's side of a release: asks a server through SSH, and the next one if it
# doesn't answer. A release goes on without the connection, and is followed again.
#
#   remote.sh plan <commit>
#   remote.sh release <commit> <id>
#
# Needs in its environment
#   SERVERS   one line for each: its address and host key, as in known_hosts
#   SSH_KEY   the private key
# Never shows an address: whoever can read the repository can read the logs of its workflows.
set -euo pipefail

action="${1:-}" commit="${2:-}" id="${3:-}"
[[ "$action" =~ ^(plan|release)$ && "$commit" =~ ^[0-9a-f]{40}$ ]] || { echo "✗ usage: remote.sh plan <commit> | release <commit> <id>" >&2; exit 2; }
[ "$action" = plan ] || [[ "$id" =~ ^[0-9a-f]{64}$ ]] || { echo "✗ The ID of the changes has 64 characters. Copy it from the run that showed them." >&2; exit 2; }
: "${SERVERS:?}" "${SSH_KEY:?}"

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
(umask 077 && printf '%s\n' "$SSH_KEY" > "$work/key" && printf '%s\n' "$SERVERS" > "$work/known_hosts")
mapfile -t addresses < <(awk 'NF >= 3 && !/^#/ { print $1 }' "$work/known_hosts" | sort -u)
[ ${#addresses[@]} -gt 0 ] || { echo "✗ SERVERS names no server." >&2; exit 2; }
if [ "${GITHUB_ACTIONS:-false}" = true ]; then
  for address in "${addresses[@]}"; do host="${address#[}"; echo "::add-mask::${host%%]*}"; done
fi

on_server() { # address, command
  local host="${1#[}" port=22
  [[ "$1" != *]:* ]] || port="${1##*:}"
  ssh -F none -T -p "$port" -i "$work/key" -o IdentitiesOnly=yes -o BatchMode=yes -o LogLevel=QUIET \
    -o UserKnownHostsFile="$work/known_hosts" -o GlobalKnownHostsFile=none -o StrictHostKeyChecking=yes \
    -o ConnectTimeout=10 -o ServerAliveInterval=10 -o ServerAliveCountMax=3 \
    "shortas-release@${host%%]*}" "$2" 2> "$work/errors" < /dev/null
}

: > "$work/output"
deadline=$((SECONDS + ${WAIT_SECONDS:-3000}))
number=0
while :; do
  if [ "$action" = plan ]; then request="plan $commit"; : > "$work/output"
  else request="release $commit $id $(wc -l < "$work/output")"; fi
  set +e
  on_server "${addresses[$((number % ${#addresses[@]}))]}" "$request" | tee -a "$work/output"
  code=${PIPESTATUS[0]}
  set -e
  # 255 is ssh itself: no connection, or it broke.
  [ "$code" = 255 ] || break
  number=$((number + 1))
  echo "Server $(((number - 1) % ${#addresses[@]} + 1)) of ${#addresses[@]} doesn't answer." >&2
  if [ "$SECONDS" -ge "$deadline" ] || { [ "$action" = plan ] && [ "$number" -ge $((${#addresses[@]} * 2)) ]; }; then
    echo "✗ No server answers. A release that has started goes on. See its result with: shortas-release --status" >&2
    exit 1
  fi
  sleep 3
done
grep '^✗' "$work/errors" >&2 || true
exit "$code"
