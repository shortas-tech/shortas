# Each service's identity, what its role may do, and its secret settings.

locals {
  table_arns  = { for name, table in aws_dynamodb_table.this : name => table.arn }
  stream_arns = { for name, stream in aws_kinesis_stream.this : name => stream.arn }

  read      = ["dynamodb:GetItem", "dynamodb:Query"]
  write     = ["dynamodb:GetItem", "dynamodb:Query", "dynamodb:Scan", "dynamodb:PutItem", "dynamodb:UpdateItem", "dynamodb:DeleteItem", "dynamodb:ConditionCheckItem"]
  lease     = ["dynamodb:GetItem", "dynamodb:Query", "dynamodb:PutItem", "dynamodb:UpdateItem", "dynamodb:ConditionCheckItem"]
  consume   = ["kinesis:ListShards", "kinesis:GetShardIterator", "kinesis:GetRecords"]
  positions = { Effect = "Allow", Action = local.lease, Resource = [local.table_arns["stream-positions"]] }

  # For the metrics container, which has the role of the service beside it.
  metrics = { Effect = "Allow", Action = ["logs:CreateLogStream", "logs:PutLogEvents"], Resource = ["${aws_cloudwatch_log_group.metrics.arn}:*"] }

  policies = {
    # Reads data and never changes it: it serves the internet.
    "click-router" = [
      { Effect = "Allow", Action = local.read, Resource = [for name in ["routes", "certificates", "user-settings", "conversions"] : local.table_arns[name]] },
      { Effect = "Allow", Action = ["kinesis:PutRecords"], Resource = [local.stream_arns["raw-clicks"], local.stream_arns["conversions"]] },
      local.metrics,
    ]
    "pages" = []
    "api" = [
      { Effect = "Allow", Action = ["s3:GetObject", "s3:PutObject", "s3:DeleteObject"], Resource = ["${aws_s3_bucket.this["images"].arn}/*"] },
      # Without it, S3 answers "forbidden" for a missing object.
      { Effect = "Allow", Action = ["s3:ListBucket"], Resource = [aws_s3_bucket.this["images"].arn] },
    ]
    "click-router-api" = [
      { Effect = "Allow", Action = local.write, Resource = flatten([for name in ["routes", "certificates", "user-settings", "conversions"] : [local.table_arns[name], "${local.table_arns[name]}/index/*"]]) },
    ]
    "click-tracker" = [
      { Effect = "Allow", Action = local.consume, Resource = [local.stream_arns["raw-clicks"]] },
      { Effect = "Allow", Action = ["kinesis:PutRecords"], Resource = [local.stream_arns["clicks"]] },
      { Effect = "Allow", Action = local.read, Resource = [local.table_arns["user-settings"]] },
      local.positions,
      local.metrics,
    ]
    "click-aggregator" = [
      { Effect = "Allow", Action = local.consume, Resource = [local.stream_arns["clicks"]] },
      local.positions,
      local.metrics,
    ]
    "conversion-attributor" = [
      { Effect = "Allow", Action = local.consume, Resource = [local.stream_arns["conversions"]] },
      local.positions,
      local.metrics,
    ]
    "click-aggregator-api" = []
    "cert-bot" = [
      { Effect = "Allow", Action = local.write, Resource = [local.table_arns["certificate-orders"], "${local.table_arns["certificate-orders"]}/index/*"] },
      { Effect = "Allow", Action = ["elasticfilesystem:ClientMount", "elasticfilesystem:ClientWrite"], Resource = [aws_efs_file_system.acme_account.arn] },
    ]
    "domain-verifier" = [
      { Effect = "Allow", Action = local.write, Resource = [local.table_arns["domains"], "${local.table_arns["domains"]}/index/*"] },
    ]
    "route-verifier" = [
      { Effect = "Allow", Action = local.write, Resource = [local.table_arns["routes-to-verify"], "${local.table_arns["routes-to-verify"]}/index/*"] },
    ]
    "route-icon-worker" = [
      { Effect = "Allow", Action = ["s3:PutObject", "s3:DeleteObject"], Resource = ["${aws_s3_bucket.this["images"].arn}/*/fav.ico"] },
    ]
    "notification-worker" = [
      { Effect = "Allow", Action = ["s3:GetObject"], Resource = ["${aws_s3_bucket.this["templates"].arn}/*"] },
      { Effect = "Allow", Action = ["s3:ListBucket"], Resource = [aws_s3_bucket.this["templates"].arn] },
      { Effect = "Allow", Action = ["ses:SendEmail"], Resource = ["arn:aws:ses:${local.region}:${local.account}:identity/*", "arn:aws:ses:${local.region}:${local.account}:configuration-set/*"] },
    ]
    "billing-sync"  = []
    "safe-browsing" = []
    "db-setup"      = []
  }

  # RabbitMQ brokers have one endpoint name for all their nodes.
  broker_host    = regex("^amqps://([^:/]+)", aws_mq_broker.this.instances[0].endpoints[0])[0]
  broker_address = "amqps://shortas:${random_password.broker.result}@${local.broker_host}:5671/%2f"

  # Secret settings, by service. Each service has one secret, with these.
  secret_names = {
    "click-router"          = ["APP__RABBITMQ__URI"]
    "click-router-api"      = ["APP__RABBITMQ__URI"]
    "click-tracker"         = ["APP__RABBITMQ__URI", "APP__REDIS__HOST"]
    "click-aggregator"      = ["APP__CLICKHOUSE__CLICK_STREAM_STORE__PASSWORD"]
    "click-aggregator-api"  = ["APP__CLICKHOUSE__PASSWORD"]
    "conversion-attributor" = ["APP__CLICKHOUSE__PASSWORD"]
    "api"                   = ["APP__DATABASE__PASSWORD", "APP__RABBITMQ__URL", "APP__DOMAIN_VERIFIER__TXT_SECRET"]
    "notification-worker"   = ["APP__DATABASE__PASSWORD", "APP__RABBITMQ__URL"]
    "billing-sync"          = ["APP__DATABASE__PASSWORD"]
    "cert-bot"              = ["CERTBOT__RABBITMQ__URI"]
    "domain-verifier"       = ["APP__RABBITMQ__URI"]
    "route-verifier"        = ["APP__RABBITMQ__URI"]
    "route-icon-worker"     = ["APP__RABBITMQ__URI"]
  }

  secret_values = {
    APP__RABBITMQ__URI                            = local.broker_address
    APP__RABBITMQ__URL                            = local.broker_address
    CERTBOT__RABBITMQ__URI                        = local.broker_address
    APP__REDIS__HOST                              = "rediss://:${random_password.cache.result}@${aws_elasticache_replication_group.this.primary_endpoint_address}:6379"
    APP__CLICKHOUSE__PASSWORD                     = random_password.clickhouse.result
    APP__CLICKHOUSE__CLICK_STREAM_STORE__PASSWORD = random_password.clickhouse.result
    APP__DOMAIN_VERIFIER__TXT_SECRET              = random_password.domain_txt.result
  }

  # Values are entered by hand; Terraform only creates the empty secret.
  external_secrets = {
    "safe-browsing" = { used_by = ["safe-browsing"], names = ["GSB_API_KEY"] }
    "polar" = {
      used_by = var.billing_enabled ? ["api", "billing-sync"] : []
      names   = ["APP__BILLING__POLAR__ACCESS_TOKEN", "APP__BILLING__POLAR__WEBHOOK_SECRET", "APP__BILLING__POLAR__PRODUCTS__PRO", "APP__BILLING__POLAR__PRODUCTS__AGENCY"]
    }
  }

  # Users the services log in to PostgreSQL as. The API's owns the schema.
  database_users = {
    "api"                 = "shortas_api"
    "notification-worker" = "shortas_notifications"
    "billing-sync"        = "shortas_billing"
  }
}

resource "random_password" "database" {
  for_each = local.database_users
  length   = 32
  special  = false # part of an address
}

# Custom domains' TXT values depend on it: it must never change.
resource "random_password" "domain_txt" {
  length  = 48
  special = false
  lifecycle {
    prevent_destroy = true
  }
}

resource "aws_secretsmanager_secret" "service" {
  for_each                = local.secret_names
  name                    = "shortas/${var.environment}/${each.key}"
  recovery_window_in_days = local.secret_recovery_days
}

resource "aws_secretsmanager_secret_version" "service" {
  for_each  = local.secret_names
  secret_id = aws_secretsmanager_secret.service[each.key].id
  secret_string = jsonencode({ for name in each.value : name => (
    name == "APP__DATABASE__PASSWORD" ? random_password.database[each.key].result : local.secret_values[name]
  ) })
}

resource "aws_secretsmanager_secret" "external" {
  for_each                = local.external_secrets
  name                    = "shortas/${var.environment}/external/${each.key}"
  recovery_window_in_days = local.secret_recovery_days
  description             = "JSON entered by hand, with: ${join(", ", each.value.names)}"
}

module "identity" {
  for_each           = toset(local.services)
  source             = "../identity"
  environment        = var.environment
  name               = each.key
  vpc_id             = contains(local.front_services, each.key) ? module.front.vpc_id : module.backend.vpc_id
  policy             = local.policies[each.key]
  allow_exec         = var.allow_exec
  log_retention_days = var.log_retention_days
  secret_arns = concat(
    [for service, secret in aws_secretsmanager_secret.service : secret.arn if service == each.key],
    [for name, secret in local.external_secrets : aws_secretsmanager_secret.external[name].arn if contains(secret.used_by, each.key)],
    each.key == "db-setup" ? local.db_setup_secrets : [],
  )
}
