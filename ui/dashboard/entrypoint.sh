#!/bin/sh
set -e

# Inject Docker Compose environment into env.js so the dashboard reads them at runtime
HTML_DIR="/usr/share/nginx/html"
ENV_JS="${HTML_DIR}/env.js"

# Escape for use inside a JavaScript string (backslash and double-quote)
escape_js() {
  printf '%s' "$1" | sed "s/\\\\/\\\\\\\\/g; s/\"/\\\\\"/g"
}

ROUTE_IMAGES_BASE_URL="${REACT_APP_ROUTE_IMAGES_BASE_URL:-}"
KEYCLOAK_URL="${REACT_APP_KEYCLOAK_URL:-}"
KEYCLOAK_CLIENT_ID="${REACT_APP_KEYCLOAK_CLIENT_ID:-}"
KEYCLOAK_REALM="${REACT_APP_KEYCLOAK_REALM:-}"
AUTH_PROVIDER="${REACT_APP_AUTH_PROVIDER:-}"
AUTH_AUTHORITY="${REACT_APP_AUTH_AUTHORITY:-}"
AUTH_CLIENT_ID="${REACT_APP_AUTH_CLIENT_ID:-}"
AUTH_COGNITO_DOMAIN="${REACT_APP_AUTH_COGNITO_DOMAIN:-}"
PROXY_API_URL="${REACT_APP_PROXY_API_URL:-}"
LANDING_URL="${REACT_APP_LANDING_URL:-}"

cat > "$ENV_JS" << EOF
window.__APP_ENV__=window.__APP_ENV__||{};
window.__APP_ENV__.REACT_APP_ROUTE_IMAGES_BASE_URL="$(escape_js "$ROUTE_IMAGES_BASE_URL")";
window.__APP_ENV__.REACT_APP_KEYCLOAK_URL="$(escape_js "$KEYCLOAK_URL")";
window.__APP_ENV__.REACT_APP_KEYCLOAK_CLIENT_ID="$(escape_js "$KEYCLOAK_CLIENT_ID")";
window.__APP_ENV__.REACT_APP_KEYCLOAK_REALM="$(escape_js "$KEYCLOAK_REALM")";
window.__APP_ENV__.REACT_APP_AUTH_PROVIDER="$(escape_js "$AUTH_PROVIDER")";
window.__APP_ENV__.REACT_APP_AUTH_AUTHORITY="$(escape_js "$AUTH_AUTHORITY")";
window.__APP_ENV__.REACT_APP_AUTH_CLIENT_ID="$(escape_js "$AUTH_CLIENT_ID")";
window.__APP_ENV__.REACT_APP_AUTH_COGNITO_DOMAIN="$(escape_js "$AUTH_COGNITO_DOMAIN")";
window.__APP_ENV__.REACT_APP_PROXY_API_URL="$(escape_js "$PROXY_API_URL")";
window.__APP_ENV__.REACT_APP_LANDING_URL="$(escape_js "$LANDING_URL")";
EOF

exec nginx -g "daemon off;"
