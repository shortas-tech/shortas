#!/usr/bin/env bash
# Sets in Keycloak's realm what differs between environments. Running it again
# changes nothing.
#
# Needs KEYCLOAK_URL, KEYCLOAK_REALM, KEYCLOAK_ADMIN_USER,
# KEYCLOAK_ADMIN_PASSWORD, DASHBOARD_HOSTNAME, ADMIN_HOSTNAME, SMTP_HOST,
# SMTP_PORT and SMTP_FROM. Optional: SMTP_USERNAME with SMTP_PASSWORD, and
# ADMIN_EMAILS, separated by commas.
set -euo pipefail

TOKEN=$(curl -sS --fail --retry 20 --retry-delay 3 --retry-all-errors \
  -d client_id=admin-cli -d grant_type=password \
  --data-urlencode "username=$KEYCLOAK_ADMIN_USER" --data-urlencode "password=$KEYCLOAK_ADMIN_PASSWORD" \
  "$KEYCLOAK_URL/realms/master/protocol/openid-connect/token" | jq -er .access_token)
export TOKEN KEYCLOAK_URL KEYCLOAK_REALM ADMIN_HOSTNAME ADMIN_EMAILS

kc() { # method path [json]
  curl -sS --fail -X "$1" "$KEYCLOAK_URL/admin/realms/$KEYCLOAK_REALM$2" \
    -H "Authorization: Bearer $TOKEN" -H "Content-Type: application/json" ${3:+-d "$3"}
}

kc PUT "" "$(jq -n '{smtpServer: ({host: env.SMTP_HOST, port: env.SMTP_PORT, from: env.SMTP_FROM, fromDisplayName: "Shortas"}
  + if (env.SMTP_USERNAME // "") == "" then {auth: "false", starttls: "false", ssl: "false"}
    else {auth: "true", user: env.SMTP_USERNAME, password: env.SMTP_PASSWORD}
      + if env.SMTP_PORT == "465" then {starttls: "false", ssl: "true"} else {starttls: "true", ssl: "false"} end
    end)}')"
echo "email: sent through $SMTP_HOST"

client=$(kc GET "/clients?clientId=shortas-dashboard" | jq -er '.[0].id')
kc PUT "/clients/$client" "$(jq -n '"https://\(env.DASHBOARD_HOSTNAME)" as $origin
  | {redirectUris: ["\($origin)/*"], webOrigins: [$origin]}')"
echo "dashboard: signs in from https://$DASHBOARD_HOSTNAME"

for script in mcp profile theme admin; do
  sh "/app/keycloak/$script-setup.sh"
done
