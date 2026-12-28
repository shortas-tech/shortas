#!/bin/sh
set -e

# Write this environment's addresses into env.js, which the pages read.
# They are the same settings the other apps use. Unset ones hide their link.
ENV_JS="/usr/share/nginx/html/env.js"

# Escape for use inside a JavaScript string (backslash and double-quote)
escape_js() {
  printf '%s' "$1" | sed "s/\\\\/\\\\\\\\/g; s/\"/\\\\\"/g"
}

cat > "$ENV_JS" << EOF
window.__APP_ENV__=window.__APP_ENV__||{};
window.__APP_ENV__.REACT_APP_DASHBOARD_URL="$(escape_js "${REACT_APP_DASHBOARD_URL:-}")";
window.__APP_ENV__.REACT_APP_PROXY_API_URL="$(escape_js "${REACT_APP_PROXY_API_URL:-}")";
window.__APP_ENV__.REACT_APP_LANDING_URL="$(escape_js "${REACT_APP_LANDING_URL:-}")";
EOF

exec nginx -g "daemon off;"
