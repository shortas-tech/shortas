#!/usr/bin/env bash
# What GitHub's two keys can do on a server, and nothing else. sshd runs this
# instead of whatever was asked for: see install.sh.
#
#   ssh.sh plan      allows "plan <commit>"
#   ssh.sh release   allows "release <commit> <id> <lines already shown>"
set -euo pipefail

release="${RELEASE_SCRIPT:-/usr/local/lib/shortas-release/release.sh}"
asked="${SSH_ORIGINAL_COMMAND:-}"
if [ "${1:-}" = plan ] && [[ "$asked" =~ ^plan\ ([0-9a-f]{40})$ ]]; then
  exec "$release" "${BASH_REMATCH[1]}" --plan < /dev/null
elif [ "${1:-}" = release ] && [[ "$asked" =~ ^release\ ([0-9a-f]{40})\ ([0-9a-f]{64})\ ([0-9]{1,6})$ ]]; then
  exec "$release" "${BASH_REMATCH[1]}" --approved "${BASH_REMATCH[2]}" "${BASH_REMATCH[3]}" < /dev/null
fi
echo "✗ This key can't do that." >&2
exit 2
