{{/* What each service needs. templates/services.yaml creates them from this
     list, and values.yaml has their copies and sizes.

     ports        name: port, "http" first
     from         services that may connect, "traefik" for our own names
     public       ports that anyone may connect to
     ready, live  name of a port and path. ready says whether to send requests
     single       two copies at once would be wrong or useless
     secrets      variable: secret/key
     nginx        a site: it needs nginx's rights and doesn't wait by itself */}}
{{- define "shortas.services" -}}
{{- $v := .Values }}
{{- $domain := required "Set domain" $v.domain }}
{{- $rust := dict "RUST_LOG" "info" "NO_COLOR" "1" "LOKI_URL" "" "APP_RUN_MODE" "production" "APP__SHUTDOWN__ACCEPT_SECONDS" $v.acceptSeconds }}
{{- $stream := dict
  "APP__EVENT_STREAM__PROVIDER" "nats"
  "APP__EVENT_STREAM__NATS__URL" "nats://nats:4222"
  "APP__EVENT_STREAM__NATS__REPLICAS" 3
  "APP__EVENT_STREAM__NATS__MAX_GIGABYTES" $v.streamGigabytes }}
{{- $mongodb := "mongodb://shortas:$(MONGODB_PASSWORD)@mongodb-rs0/?replicaSet=rs0" }}
{{- $rabbitmq := "amqp://shortas:$(RABBITMQ_PASSWORD)@rabbitmq:5672/%2f" }}
{{- $redis := "redis://:$(REDIS_PASSWORD)@redis:6379" }}
{{- $postgres := dict
  "APP__DATABASE__HOST" "postgres-rw"
  "APP__DATABASE__PORT" 5432
  "APP__DATABASE__DATABASE" "shortas" }}
{{- $postgresSecrets := dict
  "APP__DATABASE__USERNAME" "postgres-shortas/username"
  "APP__DATABASE__PASSWORD" "postgres-shortas/password" }}
{{- $images := dict
  "APP__MINIO__ENDPOINT" $v.objectStorage.endpoint
  "APP__MINIO__PUBLIC_ENDPOINT" ($v.objectStorage.publicEndpoint | default $v.objectStorage.endpoint)
  "APP__MINIO__REGION" $v.objectStorage.region
  "APP__MINIO__BUCKET" (required "Set objectStorage.bucket" $v.objectStorage.bucket) }}
{{- $imagesSecrets := dict
  "APP__MINIO__ACCESS_KEY" "object-storage/access-key"
  "APP__MINIO__SECRET_KEY" "object-storage/secret-key" }}
{{- $email := dict
  "APP__EMAIL__PROVIDER" "smtp"
  "APP__EMAIL__SMTP_HOST" (required "Set email.host" $v.email.host)
  "APP__EMAIL__SMTP_PORT" $v.email.port
  "APP__EMAIL__FROM_ADDRESS" (required "Set email.from" $v.email.from)
  "APP__EMAIL__DASHBOARD_BASE_URL" (printf "https://app.%s" $domain) }}
{{- $emailSecrets := ternary (dict
  "APP__EMAIL__SMTP_USERNAME" "email/username"
  "APP__EMAIL__SMTP_PASSWORD" "email/password") dict $v.email.login }}
{{- $polar := dict }}
{{- $polarSecrets := dict }}
{{- if $v.billing.enabled }}
{{- $polar = dict
  "APP__BILLING__POLAR__API_URL" $v.billing.url
  "APP__BILLING__POLAR__SUCCESS_URL" (printf "https://app.%s/settings?checkout={CHECKOUT_ID}" $domain)
  "APP__BILLING__POLAR__PRODUCTS__PRO" (required "Set billing.pro" $v.billing.pro)
  "APP__BILLING__POLAR__PRODUCTS__AGENCY" (required "Set billing.agency" $v.billing.agency) }}
{{- $polarSecrets = dict
  "APP__BILLING__POLAR__ACCESS_TOKEN" "polar/access-token"
  "APP__BILLING__POLAR__WEBHOOK_SECRET" "polar/webhook-secret" }}
{{- end }}
{{- $landing := ternary (printf "https://%s" $domain) "" $v.policiesPublished }}

click-router:
  priority: shortas-redirect
  ports: { http: 5800, https: 4433, metrics: 9092 }
  # The load balancer connects through the servers, and customers' own names are
  # served here. Only the servers are believed when they name the visitor.
  public: [5800, 4433]
  ready: metrics/ready
  live: metrics/health
  secrets:
    MONGODB_PASSWORD: mongodb-shortas/password
    RABBITMQ_PASSWORD: rabbitmq/password
  env: {{ merge (dict
    "APP_METRICS_ADDR" "0.0.0.0:9092"
    "APP_ENABLE_METRICS" "true"
    "APP__MONGODB__URI" $mongodb
    "APP__RABBITMQ__URI" $rabbitmq
    "APP__CONVERSIONS__ENABLED" "true"
    "APP__REDIRECT__CLICK_IDS_ENABLED" "true"
    "APP__REDIRECT__QR_IMAGES_BASE_URL" (printf "%s/%s" $v.objectStorage.endpoint $v.objectStorage.bucket)
    "APP__NETWORK__PROXY_PROTOCOL" "true"
    "APP__NETWORK__TRUSTED_PROXIES" (include "shortas.servers" .)
    ) $rust $stream | toJson }}

pages:
  priority: shortas-redirect
  nginx: true
  ports: { http: 5801 }
  from: [click-router]
  ready: http/health
  env: { APP__SHUTDOWN__ACCEPT_SECONDS: {{ $v.acceptSeconds }} }

api:
  ports: { http: 8080 }
  from: [traefik]
  ready: http/health/ready
  live: http/health/live
  secrets: {{ merge (dict
    "RABBITMQ_PASSWORD" "rabbitmq/password"
    "APP__DOMAIN_VERIFIER__TXT_SECRET" "domains/txt-secret"
    ) $postgresSecrets $imagesSecrets $emailSecrets $polarSecrets | toJson }}
  env: {{ merge (dict
    "APP__SERVER__HOST" "0.0.0.0"
    "APP__SERVER__PORT" 8080
    "APP__DATABASE__MAX_CONNECTIONS" 20
    "APP__JWT__ISSUER" (printf "https://auth.%s/realms/shortas" $domain)
    "APP__JWT__AUDIENCE" "shortas-api"
    "APP__JWT__JWKS_URL" "http://keycloak:8080/realms/shortas/protocol/openid-connect/certs"
    "APP__MCP__ENABLED" $v.mcp
    "APP__MCP__RESOURCE_URL" (printf "https://api.%s/mcp" $domain)
    "APP__CLICK_ROUTER__BASE_URL" "http://click-router-api:5810"
    "APP__CLICK_AGGREGATOR__BASE_URL" "http://click-aggregator-api:5820"
    "APP__DOMAIN_VERIFIER__BASE_URL" "http://domain-verifier:5830"
    "APP__ROUTE_VERIFIER__BASE_URL" "http://route-verifier:5831"
    "APP__ELASTICSEARCH__URL" "http://elasticsearch:9200"
    "APP__RABBITMQ__URL" "amqp://shortas:$(RABBITMQ_PASSWORD)@rabbitmq:5672"
    "APP__SHARED_DOMAINS__NAMES" (join "," $v.sharedDomains)
    "APP__TERMS__VERSION" $v.termsVersion
    ) $rust $postgres $images $email $polar | toJson }}

click-router-api:
  ports: { http: 5810 }
  from: [api, cert-bot]
  ready: http/public/ready
  live: http/public/health
  secrets:
    MONGODB_PASSWORD: mongodb-shortas/password
    RABBITMQ_PASSWORD: rabbitmq/password
  env: {{ merge (dict
    "APP__MONGODB__CONNECTION_STRING" $mongodb
    "APP__RABBITMQ__URI" $rabbitmq
    ) $rust | toJson }}

click-aggregator-api:
  ports: { http: 5820 }
  from: [api]
  ready: http/public/ready
  live: http/public/health
  secrets:
    APP__CLICKHOUSE__PASSWORD: clickhouse/password
  env: {{ toJson $rust }}

domain-verifier:
  ports: { http: 5830 }
  from: [api]
  ready: http/public/ready
  live: http/public/health
  secrets:
    MONGODB_PASSWORD: mongodb-shortas/password
    RABBITMQ_PASSWORD: rabbitmq/password
  env: {{ merge (dict
    "APP__MONGODB__CONNECTION_STRING" $mongodb
    "APP__RABBITMQ__URI" $rabbitmq
    "APP__DNS__ALLOWED_IPV4" (required "Set shortLinks.ipv4" (join "," $v.shortLinks.ipv4))
    "APP__DNS__ALLOWED_IPV6" (join "," $v.shortLinks.ipv6)
    "APP__DNS__TARGET_NAME" $v.shortLinks.targetName
    ) $rust | toJson }}

route-verifier:
  ports: { http: 5831 }
  from: [api]
  ready: http/public/ready
  live: http/public/health
  secrets:
    MONGODB_PASSWORD: mongodb-shortas/password
    RABBITMQ_PASSWORD: rabbitmq/password
  env: {{ merge (dict
    "APP__MONGODB__CONNECTION_STRING" $mongodb
    "APP__RABBITMQ__URI" $rabbitmq
    "APP__SAFE_BROWSING__BASE_URL" "http://safe-browsing:5000"
    ) $rust | toJson }}

click-tracker:
  ports: { metrics: 9093 }
  live: metrics/health
  secrets:
    MONGODB_PASSWORD: mongodb-shortas/password
    RABBITMQ_PASSWORD: rabbitmq/password
    REDIS_PASSWORD: redis/password
  env: {{ merge (dict
    "METRICS_PORT" 9093
    "APP__MONGODB__URI" $mongodb
    "APP__RABBITMQ__URI" $rabbitmq
    "APP__REDIS__HOST" $redis
    "APP__REDIS__PASSWORD" "$(REDIS_PASSWORD)"
    ) $rust $stream | toJson }}

click-aggregator:
  ports: { metrics: 9090 }
  live: metrics/health
  secrets:
    APP__CLICKHOUSE__CLICK_STREAM_STORE__PASSWORD: clickhouse/password
  env: {{ merge (dict "METRICS_PORT" 9090) $rust $stream | toJson }}

conversion-attributor:
  ports: { metrics: 9095 }
  live: metrics/health
  secrets:
    APP__CLICKHOUSE__PASSWORD: clickhouse/password
  env: {{ merge (dict "METRICS_PORT" 9095) $rust $stream | toJson }}

notification-worker:
  secrets: {{ merge (dict "RABBITMQ_PASSWORD" "rabbitmq/password") $postgresSecrets $imagesSecrets $emailSecrets | toJson }}
  env: {{ merge (dict
    "APP__DATABASE__MAX_CONNECTIONS" 5
    "APP__RABBITMQ__URL" "amqp://shortas:$(RABBITMQ_PASSWORD)@rabbitmq:5672"
    ) $rust $postgres $images $email | toJson }}

route-icon-worker:
  secrets:
    RABBITMQ_PASSWORD: rabbitmq/password
    APP__S3__ACCESS_KEY: object-storage/access-key
    APP__S3__SECRET_KEY: object-storage/secret-key
  env: {{ merge (dict
    "APP__RABBITMQ__URI" $rabbitmq
    "APP__S3__ENDPOINT" $v.objectStorage.endpoint
    "APP__S3__REGION" $v.objectStorage.region
    "APP__S3__BUCKET" $v.objectStorage.bucket
    ) $rust | toJson }}

cert-bot:
  single: true
  secrets:
    MONGODB_PASSWORD: mongodb-shortas/password
    RABBITMQ_PASSWORD: rabbitmq/password
  # Its settings start with CERTBOT instead of APP.
  env: {{ merge (dict
    "CERTBOT__ACME__DIRECTORY_URL" $v.certificates.shortLinksDirectory
    "CERTBOT__ACME__ACCOUNT_EMAIL" (required "Set certificates.email" $v.certificates.email)
    "CERTBOT__MONGODB__URI" $mongodb
    "CERTBOT__RABBITMQ__URI" $rabbitmq
    "CERTBOT__CLICK_ROUTER_API__BASE_URL" "http://click-router-api:5810"
    ) $rust | toJson }}
  volume:
    path: /etc/cert-bot
    {{- if $v.certificates.accountSecret }}
    source: { secret: { secretName: {{ $v.certificates.accountSecret }} } }
    {{- else }}
    source: { emptyDir: {} }
    {{- end }}

{{- if $v.billing.enabled }}

billing-sync:
  single: true
  secrets: {{ merge (dict) $postgresSecrets $polarSecrets | toJson }}
  env: {{ merge (dict "APP__DATABASE__MAX_CONNECTIONS" 2) $rust $postgres $polar | toJson }}
{{- end }}

safe-browsing:
  # Downloads its lists at the first start, which takes several minutes. Route
  # Verifier checks no links until they are there.
  image: mlsecproject/gglsbl-rest@sha256:13a4d9edc41b07f589562b2dc4d58afb8ff8531b84cf090610335828dc5314c0
  single: true
  ports: { http: 5000 }
  from: [route-verifier]
  secrets:
    GSB_API_KEY: safe-browsing/api-key
  env: { TIMEOUT: 120 }
  volume:
    path: /home/gglsbl/db
    source: { emptyDir: { sizeLimit: 10Gi } }

dashboard:
  nginx: true
  ports: { http: 80 }
  from: [traefik]
  ready: http/env.js
  env:
    REACT_APP_KEYCLOAK_URL: https://auth.{{ $domain }}
    REACT_APP_KEYCLOAK_CLIENT_ID: shortas-dashboard
    REACT_APP_KEYCLOAK_REALM: shortas
    REACT_APP_PROXY_API_URL: https://api.{{ $domain }}
    REACT_APP_ROUTE_IMAGES_BASE_URL: https://images.{{ $domain }}
    REACT_APP_LANDING_URL: {{ $landing | quote }}

admin:
  nginx: true
  ports: { http: 80 }
  from: [traefik]
  ready: http/env.js
  env:
    REACT_APP_KEYCLOAK_URL: https://auth.{{ $domain }}
    REACT_APP_KEYCLOAK_CLIENT_ID: shortas-admin
    REACT_APP_KEYCLOAK_REALM: shortas
    REACT_APP_PROXY_API_URL: https://api.{{ $domain }}
    REACT_APP_DASHBOARD_URL: https://app.{{ $domain }}

landing:
  nginx: true
  ports: { http: 80 }
  from: [traefik]
  ready: http/env.js
  env:
    REACT_APP_DASHBOARD_URL: https://app.{{ $domain }}
    REACT_APP_DOCS_URL: https://docs.{{ $domain }}
    REACT_APP_SALES_EMAIL: {{ $v.salesEmail }}
    REACT_APP_GA_MEASUREMENT_ID: {{ $v.measurementId | quote }}
    LEGAL_DRAFTS: {{ ternary "true" "" $v.legalDrafts | quote }}

docs:
  nginx: true
  ports: { http: 80 }
  from: [traefik]
  ready: http/env.js
  env:
    REACT_APP_DASHBOARD_URL: https://app.{{ $domain }}
    REACT_APP_PROXY_API_URL: https://api.{{ $domain }}
    REACT_APP_LANDING_URL: {{ $landing | quote }}
{{- end }}

{{/* The addresses from which the servers themselves connect to a copy: the first
     two of each server's part of the network, 10.42.<n>.0/24. Copies of services
     have other addresses, so none of them can claim to be a visitor. */}}
{{- define "shortas.servers" -}}
{{- $networks := list }}
{{- range $n := until 256 }}{{ $networks = append $networks (printf "10.42.%d.0/31" $n) }}{{ end }}
{{- join "," $networks }}
{{- end }}
