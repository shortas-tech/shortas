# Keycloak with the Shortas realm and design, for the Hetzner cluster. Build
# from the repository root.
#
# The realm is the one of the local stack without what must not reach production:
# its test user, who is an administrator, and the ways to sign in to shortas-api,
# whose password is in the repository. That client only names the audience of
# tokens. A realm that exists already isn't changed by a new image.
FROM alpine:3.22 AS realm
RUN apk add --no-cache jq
COPY infra/custom/keycloak/realm-export.json /realm.json
RUN jq '.realm = "shortas" | del(.users) | .sslRequired = "external" | .verifyEmail = true \
  | (.clients[] | select(.clientId == "shortas-api")) |= (del(.secret, .redirectUris, .webOrigins) \
    + {standardFlowEnabled: false, directAccessGrantsEnabled: false, serviceAccountsEnabled: false})' \
  /realm.json > /shortas-realm.json

FROM quay.io/keycloak/keycloak:26.8.2
COPY --from=realm /shortas-realm.json /opt/keycloak/data/import/shortas-realm.json
COPY infra/custom/keycloak/keycloak-theme/ /opt/keycloak/themes/shortas/login/
COPY infra/custom/keycloak/keycloak-theme-account/ /opt/keycloak/themes/shortas/account/
COPY infra/custom/keycloak/keycloak-theme-admin/ /opt/keycloak/themes/shortas/admin/

# No Shortas client signs in on another device; without the feature, clients of
# AI assistants can't turn it on for themselves.
RUN /opt/keycloak/bin/kc.sh build --db=postgres --health-enabled=true --metrics-enabled=true --features-disabled=device-flow
