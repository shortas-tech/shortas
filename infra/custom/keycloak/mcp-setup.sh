#!/bin/sh
# Lets MCP clients (Claude.ai, Claude Desktop, Cursor, ...) sign customers in
# to the Shortas MCP server at <api>/mcp.
#
# MCP clients register themselves with Keycloak (anonymous Dynamic Client
# Registration, RFC 7591), then use the authorization code flow with PKCE.
# This script opens anonymous registration and constrains what such clients
# may be:
#   - public clients only (confidential registrations are refused);
#   - PKCE (S256) required, no implicit or password grants;
#   - the customer must consent before the client gets a token;
#   - redirect URIs must be https, loopback http, or a private app scheme
#     (e.g. cursor://), never wildcards.
# It also adds the `shortas-mcp` client scope as a realm default, so tokens
# from these clients carry aud=shortas-api and the API accepts them, and the
# consent screen says what the client gets.
#
# Run on every Keycloak start by the realm setup container. Idempotent. It
# owns the realm's client policies and profiles: it replaces them wholesale.
#
# Needs: sh, curl, jq. Environment: KEYCLOAK_URL, KEYCLOAK_REALM, and TOKEN
# (an admin access token) or KEYCLOAK_ADMIN_USER / KEYCLOAK_ADMIN_PASSWORD.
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

# 1. The default anonymous "Trusted Hosts" registration policy refuses every
#    registration from outside the server, so remove it. The other default
#    anonymous policies (max clients, allowed scopes, consent, ...) stay.
REALM_ID=$(kc GET "" | jq -r .id)
kc GET "/components?parent=$REALM_ID&type=org.keycloak.services.clientregistration.policy.ClientRegistrationPolicy" \
  | jq -r '.[] | select(.subType == "anonymous" and .providerId == "trusted-hosts") | .id' \
  | while read -r id; do
      kc DELETE "/components/$id" && echo "mcp: removed anonymous trusted-hosts registration policy"
    done

# 2. What a dynamically registered client must look like.
kc PUT /client-policies/profiles '{
  "profiles": [
    { "name": "mcp-dcr", "description": "Constraints for dynamically registered MCP clients",
      "executors": [
        { "executor": "pkce-enforcer", "configuration": { "auto-configure": "true" } },
        { "executor": "reject-implicit-grant", "configuration": { "auto-configure": "true" } },
        { "executor": "reject-ropc-grant", "configuration": { "auto-configure": "true" } },
        { "executor": "consent-required", "configuration": { "auto-configure": "true" } },
        { "executor": "secure-redirect-uris-enforcer", "configuration": {
            "allow-ipv4-loopback-address": "true", "allow-ipv6-loopback-address": "true",
            "allow-private-use-uri-scheme": "true", "allow-http-scheme": "true",
            "allow-wildcard-context-path": "false", "oauth-2-1-compliant": "false", "allow-open-redirect": "false" } },
        { "executor": "secure-client-uris-pattern", "configuration": {
            "client-uri-fields": ["redirectUris", "postLogoutRedirectUris"],
            "allowed-patterns": [
              "^https://[^*\\s]+$",
              "^http://(127\\.0\\.0\\.1|\\[::1\\]|localhost)(:[0-9]{1,5})?(/[^*\\s]*)?$",
              "^(?!(?:https?|javascript|data|file|vbscript):)[a-zA-Z][a-zA-Z0-9+.-]*:/[^*\\s]*$"
            ] } }
      ] },
    { "name": "mcp-dcr-reject", "description": "Refuse the request",
      "executors": [ { "executor": "reject-request", "configuration": {} } ] }
  ] }' >/dev/null && echo "mcp: client profiles set"

# 3. Apply them to anonymous registrations and later self-updates.
#
# Keycloak checks a policy on every request and skips the conditions that don't
# apply to it. "client-updater-context" only applies to registrations, so when a
# client signs in, "confidential" alone would decide, and shortas-api would be
# refused. Its attribute shortas.own keeps it out of the policy.
OWN=$(kc GET "/clients?clientId=shortas-api" | jq -c '.[0] // empty | .attributes["shortas.own"] = "true"')
if [ -n "$OWN" ]; then
  kc PUT "/clients/$(echo "$OWN" | jq -r .id)" "$OWN" >/dev/null && echo "mcp: shortas-api marked as our own client"
fi
kc PUT /client-policies/policies '{
  "policies": [
    { "name": "mcp-dcr", "description": "MCP clients registered without credentials", "enabled": true,
      "conditions": [ { "condition": "client-updater-context",
        "configuration": { "update-client-source": ["ByAnonymous", "ByRegistrationAccessToken"] } } ],
      "profiles": ["mcp-dcr"] },
    { "name": "mcp-dcr-public-only", "description": "Anonymous registrations must be public clients", "enabled": true,
      "conditions": [
        { "condition": "client-updater-context",
          "configuration": { "update-client-source": ["ByAnonymous", "ByRegistrationAccessToken"] } },
        { "condition": "client-access-type", "configuration": { "type": ["confidential"] } },
        { "condition": "client-attributes",
          "configuration": { "attributes": "[{\"key\":\"shortas.own\",\"value\":\"true\"}]", "is-negative-logic": true } } ],
      "profiles": ["mcp-dcr-reject"] }
  ] }' >/dev/null && echo "mcp: client policies set"

# 4. The shortas-mcp scope: audience shortas-api, and the consent screen text.
SCOPE='{
  "name": "shortas-mcp", "protocol": "openid-connect",
  "description": "Access to the Shortas API for MCP clients",
  "attributes": { "include.in.token.scope": "false", "display.on.consent.screen": "true",
                  "consent.screen.text": "Read and change your Shortas links and see their analytics" } }'
SCOPE_ID=$(kc GET /client-scopes | jq -r '.[] | select(.name == "shortas-mcp") | .id')
if [ -z "$SCOPE_ID" ]; then
  kc POST /client-scopes "$SCOPE" >/dev/null
  SCOPE_ID=$(kc GET /client-scopes | jq -r '.[] | select(.name == "shortas-mcp") | .id')
  echo "mcp: created client scope shortas-mcp"
else
  kc PUT "/client-scopes/$SCOPE_ID" "$(echo "$SCOPE" | jq --arg id "$SCOPE_ID" '. + {id: $id}')" >/dev/null
fi
if ! kc GET "/client-scopes/$SCOPE_ID/protocol-mappers/models" | jq -e '.[] | select(.name == "shortas-api audience")' >/dev/null; then
  kc POST "/client-scopes/$SCOPE_ID/protocol-mappers/models" '{
    "name": "shortas-api audience", "protocol": "openid-connect", "protocolMapper": "oidc-audience-mapper",
    "config": { "included.client.audience": "shortas-api", "access.token.claim": "true",
                "id.token.claim": "false", "introspection.token.claim": "true" } }' >/dev/null
  echo "mcp: added shortas-api audience mapper"
fi
if ! kc GET /default-default-client-scopes | jq -e --arg id "$SCOPE_ID" '.[] | select(.id == $id)' >/dev/null; then
  kc PUT "/default-default-client-scopes/$SCOPE_ID" >/dev/null
fi
echo "mcp: shortas-mcp is a realm default client scope"
