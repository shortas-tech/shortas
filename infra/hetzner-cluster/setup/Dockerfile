# What a release to the Hetzner cluster prepares: ClickHouse's tables, the
# templates of emails and Keycloak's settings. Build from the repository root.
FROM alpine:3.22

RUN apk add --no-cache aws-cli bash curl jq

WORKDIR /app
COPY infra/hetzner-cluster/setup/ ./
COPY redirect/click-aggregator-api/migrations/ ./migrations/
COPY redirect/click-aggregator-api/scripts/apply_migrations.sh ./scripts/
COPY workers/notification-templates/ ./notification-templates/
COPY infra/custom/keycloak/admin-setup.sh infra/custom/keycloak/mcp-setup.sh infra/custom/keycloak/profile-setup.sh infra/custom/keycloak/theme-setup.sh ./keycloak/

USER 65534
ENV HOME=/tmp
