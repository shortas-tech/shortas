#!/bin/sh
set -e

# Write the Compose environment into env.js so the app reads it at runtime.
ENV_JS="/usr/share/nginx/html/env.js"

# Escape for use inside a JavaScript string (backslash and double quote).
escape_js() {
  printf '%s' "$1" | sed "s/\\\\/\\\\\\\\/g; s/\"/\\\\\"/g"
}

cat > "$ENV_JS" << EOF
window.__APP_ENV__=window.__APP_ENV__||{};
window.__APP_ENV__.REACT_APP_KEYCLOAK_URL="$(escape_js "${REACT_APP_KEYCLOAK_URL:-}")";
window.__APP_ENV__.REACT_APP_KEYCLOAK_CLIENT_ID="$(escape_js "${REACT_APP_KEYCLOAK_CLIENT_ID:-}")";
window.__APP_ENV__.REACT_APP_KEYCLOAK_REALM="$(escape_js "${REACT_APP_KEYCLOAK_REALM:-}")";
window.__APP_ENV__.REACT_APP_AUTH_PROVIDER="$(escape_js "${REACT_APP_AUTH_PROVIDER:-}")";
window.__APP_ENV__.REACT_APP_AUTH_AUTHORITY="$(escape_js "${REACT_APP_AUTH_AUTHORITY:-}")";
window.__APP_ENV__.REACT_APP_AUTH_CLIENT_ID="$(escape_js "${REACT_APP_AUTH_CLIENT_ID:-}")";
window.__APP_ENV__.REACT_APP_AUTH_COGNITO_DOMAIN="$(escape_js "${REACT_APP_AUTH_COGNITO_DOMAIN:-}")";
window.__APP_ENV__.REACT_APP_PROXY_API_URL="$(escape_js "${REACT_APP_PROXY_API_URL:-}")";
window.__APP_ENV__.REACT_APP_DASHBOARD_URL="$(escape_js "${REACT_APP_DASHBOARD_URL:-}")";
EOF

exec nginx -g "daemon off;"
