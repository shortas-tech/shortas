#!/bin/sh
set -e

# Inject Docker Compose environment into env.js so the landing page reads it at runtime
HTML_DIR="/usr/share/nginx/html"
ENV_JS="${HTML_DIR}/env.js"

# Test servers and the local stack show the policies before they are published,
# marked as drafts.
if [ "${LEGAL_DRAFTS:-}" = true ]; then
  cp -R /usr/share/nginx/drafts/. "$HTML_DIR/"
fi

# Escape for use inside a JavaScript string (backslash and double-quote)
escape_js() {
  printf '%s' "$1" | sed "s/\\\\/\\\\\\\\/g; s/\"/\\\\\"/g"
}

DASHBOARD_URL="${REACT_APP_DASHBOARD_URL:-}"
SALES_EMAIL="${REACT_APP_SALES_EMAIL:-}"
DOCS_URL="${REACT_APP_DOCS_URL:-}"
GA_MEASUREMENT_ID="${REACT_APP_GA_MEASUREMENT_ID:-}"

cat > "$ENV_JS" << EOF
window.__APP_ENV__=window.__APP_ENV__||{};
window.__APP_ENV__.REACT_APP_DASHBOARD_URL="$(escape_js "$DASHBOARD_URL")";
window.__APP_ENV__.REACT_APP_SALES_EMAIL="$(escape_js "$SALES_EMAIL")";
window.__APP_ENV__.REACT_APP_DOCS_URL="$(escape_js "$DOCS_URL")";
window.__APP_ENV__.REACT_APP_GA_MEASUREMENT_ID="$(escape_js "$GA_MEASUREMENT_ID")";
EOF

exec nginx -g "daemon off;"
