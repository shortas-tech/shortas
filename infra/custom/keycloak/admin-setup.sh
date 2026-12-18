#!/bin/sh
# Sets up sign-in to the admin panel (ui/admin) on a realm that already exists.
#
# The realm import skips a realm that is already there, so a deployment made
# before the admin panel has neither the `admin` realm role nor the
# `shortas-admin` client. This script:
#   1. creates the `admin` realm role if it is missing;
#   2. creates the `shortas-admin` client if it is missing (public, PKCE,
#      tokens for the shortas-api audience, like shortas-dashboard);
#   3. with ADMIN_HOSTNAME, lets that client redirect only to
#      https://$ADMIN_HOSTNAME;
#   4. with ADMIN_EMAILS (comma-separated), gives each of those users the
#      `admin` role. A user must have signed up first; one who has not is
#      reported and skipped.
# It never takes the role away: remove it in the Keycloak admin console
# (Users > the user > Role mapping) to revoke access.
#
# Run on every Keycloak start by the realm setup container. Idempotent.
#
# Needs: sh, curl, jq. Environment: KEYCLOAK_URL, KEYCLOAK_REALM, TOKEN (an
# admin access token) or KEYCLOAK_ADMIN_USER / KEYCLOAK_ADMIN_PASSWORD;
# optional ADMIN_HOSTNAME and ADMIN_EMAILS.
set -eu

: "${KEYCLOAK_URL:?}" "${KEYCLOAK_REALM:?}"
if [ -z "${TOKEN:-}" ]; then
  TOKEN=$(curl -sf -d client_id=admin-cli -d grant_type=password \
    --data-urlencode "username=${KEYCLOAK_ADMIN_USER:?}" --data-urlencode "password=${KEYCLOAK_ADMIN_PASSWORD:?}" \
    "$KEYCLOAK_URL/realms/master/protocol/openid-connect/token" | jq -r .access_token)
fi
ADMIN="$KEYCLOAK_URL/admin/realms/$KEYCLOAK_REALM"

kc() { # method path [json]
  if [ $# -ge 3 ]; then
    curl -sf -X "$1" "$ADMIN$2" -H "Authorization: Bearer $TOKEN" -H "Content-Type: application/json" -d "$3"
  else
    curl -sf -X "$1" "$ADMIN$2" -H "Authorization: Bearer $TOKEN"
  fi
}

# 1. The role the API and the admin panel check.
if ! kc GET /roles/admin >/dev/null 2>&1; then
  kc POST /roles '{"name":"admin","description":"System administrator: uses the admin panel and the /api/v1/admin endpoints"}' \
    && echo "admin: created the admin realm role"
fi
ROLE=$(kc GET /roles/admin | jq -c '[{id, name}]')

# 2. The admin panel's own client, so its sessions are apart from the dashboard's.
CLIENT_ID=$(kc GET "/clients?clientId=shortas-admin" | jq -r '.[0].id // empty')
if [ -z "$CLIENT_ID" ]; then
  kc POST /clients '{
    "clientId": "shortas-admin", "name": "Shortas Admin", "enabled": true, "protocol": "openid-connect",
    "publicClient": true, "standardFlowEnabled": true, "directAccessGrantsEnabled": false,
    "redirectUris": ["http://localhost:3003/*"], "webOrigins": ["http://localhost:3003"],
    "attributes": { "pkce.code.challenge.method": "S256", "access.token.lifespan": "300",
                    "post.logout.redirect.uris": "http://localhost:3003/*" },
    "protocolMappers": [ { "name": "shortas-api-audience", "protocol": "openid-connect",
      "protocolMapper": "oidc-audience-mapper",
      "config": { "included.client.audience": "shortas-api", "id.token.claim": "false", "access.token.claim": "true" } } ]
  }' && echo "admin: created the shortas-admin client"
  CLIENT_ID=$(kc GET "/clients?clientId=shortas-admin" | jq -r '.[0].id')
fi

# 3. Only the admin panel's real address may receive its sign-ins.
if [ -n "${ADMIN_HOSTNAME:-}" ]; then
  kc GET "/clients/$CLIENT_ID" \
    | jq --arg origin "https://$ADMIN_HOSTNAME" \
        '.redirectUris = [$origin + "/*"] | .webOrigins = [$origin] | .attributes["post.logout.redirect.uris"] = $origin + "/*"' \
    | curl -sf -o /dev/null -X PUT "$ADMIN/clients/$CLIENT_ID" -H "Authorization: Bearer $TOKEN" \
        -H "Content-Type: application/json" -d @- \
    && echo "admin: shortas-admin redirects to https://$ADMIN_HOSTNAME"
fi

# 4. Who is a system administrator.
echo "${ADMIN_EMAILS:-}" | tr ',' '\n' | while read -r email; do
  email=$(echo "$email" | tr -d '[:space:]')
  [ -n "$email" ] || continue
  USER_ID=$(curl -sf -G "$ADMIN/users" -H "Authorization: Bearer $TOKEN" \
    --data-urlencode "email=$email" --data-urlencode "exact=true" | jq -r '.[0].id // empty')
  if [ -z "$USER_ID" ]; then
    echo "admin: no user with email $email yet: they must sign up first"
    continue
  fi
  kc POST "/users/$USER_ID/role-mappings/realm" "$ROLE" && echo "admin: $email has the admin role"
done
