# Prepares the databases for a release: PostgreSQL users and ClickHouse
# migrations. Runs once per release, as an ECS task. Build from the repository
# root.
FROM alpine:3.20

RUN apk add --no-cache bash curl postgresql16-client

WORKDIR /app
COPY infra/aws/db-setup/ ./
COPY redirect/click-aggregator-api/migrations/ ./migrations/
COPY redirect/click-aggregator-api/scripts/apply_migrations.sh ./scripts/

USER nobody
ENTRYPOINT ["bash", "/app/setup.sh"]
