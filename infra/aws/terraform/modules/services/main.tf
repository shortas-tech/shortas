# The ECS services. A release changes only this: the image tag.
#
# Settings are the ones in docs/operate/aws-settings.md. Secret ones are in
# each service's identity: see modules/platform/access.tf.

variable "platform" {
  description = "The `platform` output of modules/platform."
  type        = any
}

variable "image_tag" {
  description = "Tag of our images, such as a commit."
  type        = string
}

variable "safe_browsing_tag" {
  description = "Tag of the copied Safe Browsing image."
  type        = string
}

variable "metrics_agent_tag" {
  description = "Tag of the copied CloudWatch agent."
  type        = string
}

variable "sizes" {
  description = "Exceptions from the default size and number of tasks, by service."
  type = map(object({
    cpu       = optional(number)
    memory    = optional(number)
    count_min = optional(number)
    count_max = optional(number)
  }))
  default = {}
}

variable "spot_workers" {
  description = "Run backend services on spare capacity, which AWS can take back."
  type        = bool
  default     = false
}

variable "acme_directory" {
  description = "Let's Encrypt's address. Use its staging one while testing."
  type        = string
}

variable "acme_email" {
  type = string
}

locals {
  p       = var.platform
  tables  = local.p.tables
  streams = local.p.streams
  front   = ["click-router", "pages", "api"]

  common = {
    APP_RUN_MODE = "aws"
    LOKI_URL     = "" # off: logs go to CloudWatch
    RUST_LOG     = "info"
    NO_COLOR     = "1" # or colour codes get into the logs and break searches
  }

  database = { for service, user in local.p.database_users : service => {
    APP__DATABASE__HOST     = local.p.database_host
    APP__DATABASE__USERNAME = user
    APP__DATABASE__DATABASE = "shortas"
  } }

  email = {
    APP__EMAIL__FROM_ADDRESS       = local.p.email_from
    APP__EMAIL__DASHBOARD_BASE_URL = "https://app.${local.p.domain}"
  }

  polar = local.p.billing_enabled ? {
    APP__BILLING__POLAR__SUCCESS_URL = "https://app.${local.p.domain}/settings?checkout={CHECKOUT_ID}"
  } : {}

  router_tables = {
    APP__AWS__DYNAMO__ROUTES_TABLE        = local.tables["routes"]
    APP__AWS__DYNAMO__ENCRYPTION_TABLE    = local.tables["certificates"]
    APP__AWS__DYNAMO__USER_SETTINGS_TABLE = local.tables["user-settings"]
    APP__AWS__DYNAMO__CONVERSIONS_TABLE   = local.tables["conversions"]
  }

  settings = {
    "click-router" = merge(local.common, local.router_tables, {
      APP_METRICS_ADDR                              = "0.0.0.0:9092"
      APP__EVENT_STREAM__KINESIS__HIT_STREAM        = local.streams["raw-clicks"]
      APP__EVENT_STREAM__KINESIS__CONVERSION_STREAM = local.streams["conversions"]
      APP__REDIRECT__NOT_FOUND_URL                  = "http://pages.front.internal:5801/not-found?domain={}"
      APP__REDIRECT__INDEX_URL                      = "http://pages.front.internal:5801/index?domain={}"
      APP__REDIRECT__BLOCKED_URL                    = "http://pages.front.internal:5801/blocked?reason={}"
      APP__REDIRECT__QR_IMAGES_BASE_URL             = "https://${local.p.images_bucket}.s3.${local.p.region}.amazonaws.com"
    })
    "pages"            = {}
    "click-router-api" = merge(local.common, local.router_tables)
    "click-tracker" = merge(local.common, {
      APP__EVENT_STREAM__KINESIS__HIT_STREAM      = local.streams["raw-clicks"]
      APP__EVENT_STREAM__KINESIS__CLICK_STREAM    = local.streams["clicks"]
      APP__EVENT_STREAM__KINESIS__POSITIONS_TABLE = local.tables["stream-positions"]
      APP__AWS__DYNAMO__USER_SETTINGS_TABLE       = local.tables["user-settings"]
    })
    "click-aggregator" = merge(local.common, {
      APP__EVENT_STREAM__KINESIS__CLICK_STREAM    = local.streams["clicks"]
      APP__EVENT_STREAM__KINESIS__POSITIONS_TABLE = local.tables["stream-positions"]
      APP__CLICKHOUSE__CLICK_STREAM_STORE__URL    = local.p.clickhouse_url
      APP__CLICKHOUSE__CLICK_STREAM_STORE__USER   = "default"
    })
    "conversion-attributor" = merge(local.common, {
      APP__EVENT_STREAM__KINESIS__CONVERSION_STREAM = local.streams["conversions"]
      APP__EVENT_STREAM__KINESIS__POSITIONS_TABLE   = local.tables["stream-positions"]
      APP__CLICKHOUSE__URL                          = local.p.clickhouse_url
      APP__CLICKHOUSE__USER                         = "default"
    })
    "click-aggregator-api" = merge(local.common, {
      APP__CLICKHOUSE__URL  = local.p.clickhouse_url
      APP__CLICKHOUSE__USER = "default"
    })
    "api" = merge(local.common, local.database["api"], local.email, local.polar, {
      APP__JWT__ISSUER                = local.p.cognito_issuer
      APP__JWT__JWKS_URL              = "${local.p.cognito_issuer}/.well-known/jwks.json"
      APP__JWT__ALLOWED_CLIENTS       = join(",", local.p.cognito_clients)
      APP__JWT__USERINFO_URL          = "${local.p.cognito_login}/oauth2/userInfo"
      APP__CLICK_ROUTER__BASE_URL     = "${local.p.internal_apis_url}:5810"
      APP__CLICK_AGGREGATOR__BASE_URL = "${local.p.internal_apis_url}:5820"
      APP__DOMAIN_VERIFIER__BASE_URL  = "${local.p.internal_apis_url}:5830"
      APP__ROUTE_VERIFIER__BASE_URL   = "${local.p.internal_apis_url}:5831"
      APP__ELASTICSEARCH__URL         = local.p.search_url
      APP__MINIO__BUCKET              = local.p.images_bucket
      APP__SHARED_DOMAINS__NAMES      = join(",", local.p.shared_domains)
      APP__TERMS__VERSION             = local.p.terms_version
    })
    "notification-worker" = merge(local.common, local.database["notification-worker"], local.email, {
      APP__MINIO__BUCKET = local.p.templates_bucket
    })
    "billing-sync" = merge(local.common, local.database["billing-sync"], local.polar)
    "cert-bot" = merge(local.common, {
      CERTBOT__ACME__DIRECTORY_URL        = var.acme_directory
      CERTBOT__ACME__ACCOUNT_EMAIL        = var.acme_email
      CERTBOT__CLICK_ROUTER_API__BASE_URL = "http://click-router-api.backend.internal:5810"
      CERTBOT__AWS__DYNAMO__ORDERS_TABLE  = local.tables["certificate-orders"]
    })
    "domain-verifier" = merge(local.common, {
      APP__AWS__DYNAMO__DOMAINS_TABLE = local.tables["domains"]
      APP__DNS__ALLOWED_IPV4          = join(",", local.p.router_addresses)
    })
    "route-verifier" = merge(local.common, {
      APP__AWS__DYNAMO__ROUTES_TABLE = local.tables["routes-to-verify"]
      APP__SAFE_BROWSING__BASE_URL   = "http://safe-browsing.backend.internal:5000"
    })
    "route-icon-worker" = merge(local.common, { APP__S3__BUCKET = local.p.images_bucket })
    "safe-browsing"     = { TIMEOUT = "120" }
  }

  # What differs from: 256 CPU units, 512 MB, one task, no ports.
  # Images other than api, notification-worker and billing-sync start with
  # `-r production`, which wins over APP_RUN_MODE.
  services = {
    "click-router" = {
      cpu     = 512, memory = 1024, count = 2
      command = ["-r", "aws"] # after the image's entrypoint
      ports   = [5800, 4433, 9092]
      health  = "curl -sf http://localhost:9092/health || exit 1"
      targets = { "5800" = local.p.router_target_groups["80"], "4433" = local.p.router_target_groups["443"] }
    }
    "pages" = {
      count  = 2, ports = [5801], discover = true
      health = "wget -q --spider http://127.0.0.1:5801/health || exit 1"
    }
    "api" = {
      cpu     = 512, memory = 1024, count = 2, ports = [8080]
      health  = "curl -sf http://localhost:8080/health/live || exit 1"
      targets = { "8080" = local.p.api_target_group }
    }
    "click-router-api" = {
      count  = 2, ports = [5810], discover = true, run = true
      health = "curl -sf http://localhost:5810/public/health || exit 1"
    }
    "click-aggregator-api" = {
      count  = 2, ports = [5820], run = true
      health = "curl -sf http://localhost:5820/public/health || exit 1"
    }
    "domain-verifier" = {
      ports  = [5830], run = true
      health = "curl -sf http://localhost:5830/public/health || exit 1"
    }
    "route-verifier" = {
      ports  = [5831], run = true
      health = "curl -sf http://localhost:5831/public/health || exit 1"
    }
    "click-tracker" = {
      cpu    = 512, memory = 1024, single = true, run = true, ports = [9093]
      health = "curl -sf http://localhost:9093/health || exit 1"
    }
    "click-aggregator" = {
      cpu    = 512, memory = 1024, single = true, run = true, ports = [9090]
      health = "curl -sf http://localhost:9090/health || exit 1"
    }
    "conversion-attributor" = {
      single = true, run = true, ports = [9095]
      health = "curl -sf http://localhost:9095/health || exit 1"
    }
    "cert-bot" = {
      single = true, run = true
      volume = merge(local.p.acme_account, { path = "/etc/cert-bot" })
    }
    "route-icon-worker"   = { run = true }
    "notification-worker" = {}
    "billing-sync"        = { single = true }
    # Downloads its lists at the first start, which takes several minutes.
    "safe-browsing" = {
      cpu    = 512, memory = 1024, ports = [5000], discover = true, start = 600
      health = "wget -q -O /dev/null http://127.0.0.1:5000/gglsbl/v1/status || exit 1"
    }
  }

  # Without paid plans it would exit at once, again and again.
  running = { for name, service in local.services : name => service if name != "billing-sync" || local.p.billing_enabled }
}

module "service" {
  for_each    = local.running
  source      = "../service"
  name        = each.key
  environment = local.p.environment
  region      = local.p.region
  cluster_arn = local.p.cluster_arn
  image       = "${local.p.repositories[each.key]}:${each.key == "safe-browsing" ? var.safe_browsing_tag : var.image_tag}"
  identity    = local.p.identities[each.key]
  external_secrets = [
    for secret in values(local.p.external_secrets) : { arn = secret.arn, names = secret.names } if contains(secret.used_by, each.key)
  ]

  # Click Router and pages have no route to the internet; the API needs one.
  subnet_ids = (
    each.key == "api" ? local.p.front_private_subnets :
    contains(local.front, each.key) ? local.p.front_isolated_subnets :
    local.p.backend_private_subnets
  )

  cpu            = coalesce(try(var.sizes[each.key].cpu, null), try(each.value.cpu, 256))
  memory         = coalesce(try(var.sizes[each.key].memory, null), try(each.value.memory, 512))
  count_min      = coalesce(try(var.sizes[each.key].count_min, null), try(each.value.count, 1))
  count_max      = coalesce(try(var.sizes[each.key].count_max, null), try(var.sizes[each.key].count_min, null), try(each.value.count, 1))
  command        = try(each.value.command, try(each.value.run, false) ? ["./${each.key}", "-r", "aws"] : null)
  settings       = local.settings[each.key]
  ports          = try(each.value.ports, [])
  health_command = try(each.value.health, null)
  start_seconds  = try(each.value.start, 60)
  single         = try(each.value.single, false)
  spot           = var.spot_workers && !contains(local.front, each.key)
  allow_exec     = local.p.allow_exec
  volume         = try(each.value.volume, null)
  metrics = !contains(keys(local.metrics), each.key) ? null : merge(local.metrics[each.key], {
    image     = "${local.p.repositories["cloudwatch-agent"]}:${var.metrics_agent_tag}"
    log_group = local.p.metrics_log_group
    namespace = local.p.metrics_namespace
  })
  namespace = try(each.value.discover, false) ? { id = local.p.namespaces[contains(local.front, each.key) ? "front" : "backend"] } : null
  target_groups = merge(
    try(each.value.targets, {}),
    { for name, arn in local.p.internal_api_target_groups : tostring(local.services[name].ports[0]) => arn if name == each.key },
  )
}

output "task_definitions" {
  description = "What each service must run after a release."
  value       = { for name, service in module.service : name => service.task_definition }
}

output "variables" {
  description = "Names of the variables each service gets."
  value       = { for name, service in module.service : name => service.variables }
}

output "settings" {
  value = { for name, service in module.service : name => service.settings }
}

output "security_groups" {
  value = { for name, service in module.service : name => service.security_group_ids }
}
