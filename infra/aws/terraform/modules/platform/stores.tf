# Databases and queues in the backend VPC. None has a public address, and
# each accepts only the connections in connections.tf.

# ── Aurora PostgreSQL ────────────────────────────────────────────────────

resource "aws_db_subnet_group" "this" {
  name       = local.prefix
  subnet_ids = module.backend.isolated_subnet_ids
}

# Made here, or AWS would make one that keeps logs forever.
resource "aws_cloudwatch_log_group" "database" {
  name              = "/aws/rds/cluster/${local.prefix}/postgresql"
  retention_in_days = var.log_retention_days
}

resource "aws_rds_cluster" "this" {
  cluster_identifier = local.prefix
  engine             = "aurora-postgresql"
  engine_mode        = "provisioned"
  engine_version     = "15"
  database_name      = "shortas"

  # Only for creating the services' own users. AWS makes and rotates it.
  master_username             = "shortas_admin"
  manage_master_user_password = true

  # Lets operators run SQL through AWS's API, as nothing outside the network
  # can connect. Needs IAM access to the administrator's secret, which no
  # service has.
  enable_http_endpoint = true

  db_subnet_group_name   = aws_db_subnet_group.this.name
  vpc_security_group_ids = [local.groups["database"]]

  storage_encrypted            = true
  deletion_protection          = var.protected
  skip_final_snapshot          = !var.highly_available
  final_snapshot_identifier    = "${local.prefix}-final"
  backup_retention_period      = var.highly_available ? 14 : 3
  preferred_backup_window      = "03:00-04:00"
  preferred_maintenance_window = "sun:04:00-sun:05:00"
  copy_tags_to_snapshot        = true

  enabled_cloudwatch_logs_exports = ["postgresql"]
  depends_on                      = [aws_cloudwatch_log_group.database]

  serverlessv2_scaling_configuration {
    min_capacity = var.sizes.database_min_capacity
    max_capacity = var.sizes.database_max_capacity
  }
}

resource "aws_rds_cluster_instance" "this" {
  count                        = var.highly_available ? 2 : 1
  identifier                   = "${local.prefix}-${count.index + 1}"
  cluster_identifier           = aws_rds_cluster.this.id
  instance_class               = "db.serverless"
  engine                       = aws_rds_cluster.this.engine
  engine_version               = aws_rds_cluster.this.engine_version
  db_subnet_group_name         = aws_db_subnet_group.this.name
  publicly_accessible          = false
  performance_insights_enabled = true
}

# ── Redis ────────────────────────────────────────────────────────────────

resource "random_password" "cache" {
  length  = 32
  special = false
}

resource "aws_elasticache_subnet_group" "this" {
  name       = local.prefix
  subnet_ids = module.backend.isolated_subnet_ids
}

resource "aws_elasticache_replication_group" "this" {
  replication_group_id       = local.prefix
  description                = "Visitor sessions"
  engine                     = "redis"
  engine_version             = "7.1"
  parameter_group_name       = "default.redis7"
  node_type                  = var.sizes.cache_node
  num_cache_clusters         = var.highly_available ? 2 : 1
  automatic_failover_enabled = var.highly_available
  multi_az_enabled           = var.highly_available
  subnet_group_name          = aws_elasticache_subnet_group.this.name
  security_group_ids         = [local.groups["cache"]]
  at_rest_encryption_enabled = true
  transit_encryption_enabled = true
  auth_token                 = random_password.cache.result
  snapshot_retention_limit   = var.highly_available ? 7 : 0
  apply_immediately          = !var.highly_available
}

# ── RabbitMQ ─────────────────────────────────────────────────────────────

resource "random_password" "broker" {
  length  = 32
  special = false # part of an address
}

resource "aws_mq_broker" "this" {
  broker_name                = local.prefix
  engine_type                = "RabbitMQ"
  engine_version             = "3.13"
  host_instance_type         = var.sizes.broker_instance
  deployment_mode            = var.highly_available ? "CLUSTER_MULTI_AZ" : "SINGLE_INSTANCE"
  subnet_ids                 = var.highly_available ? module.backend.isolated_subnet_ids : slice(module.backend.isolated_subnet_ids, 0, 1)
  security_groups            = [local.groups["broker"]]
  publicly_accessible        = false
  auto_minor_version_upgrade = true # required by RabbitMQ 3.13

  user {
    username = "shortas"
    password = random_password.broker.result
  }

  encryption_options {
    use_aws_owned_key = true
  }

  logs {
    general = true
  }

  maintenance_window_start_time {
    day_of_week = "SUNDAY"
    time_of_day = "04:00"
    time_zone   = "UTC"
  }
}

# ── OpenSearch ───────────────────────────────────────────────────────────

resource "aws_opensearch_domain" "this" {
  domain_name    = local.prefix
  engine_version = "OpenSearch_2.19"

  cluster_config {
    instance_type          = var.sizes.search_instance
    instance_count         = var.highly_available ? 2 : 1
    zone_awareness_enabled = var.highly_available
    dynamic "zone_awareness_config" {
      for_each = var.highly_available ? [1] : []
      content {
        availability_zone_count = 2
      }
    }
  }

  vpc_options {
    subnet_ids         = slice(module.backend.isolated_subnet_ids, 0, var.highly_available ? 2 : 1)
    security_group_ids = [local.groups["search"]]
  }

  ebs_options {
    ebs_enabled = true
    volume_type = "gp3"
    volume_size = var.sizes.search_volume_gb
  }

  encrypt_at_rest {
    enabled = true
  }

  node_to_node_encryption {
    enabled = true
  }

  domain_endpoint_options {
    enforce_https       = true
    tls_security_policy = "Policy-Min-TLS-1-2-PFS-2023-10"
  }

  # The Management API doesn't sign its requests, so who may connect is
  # decided by the security groups alone.
  access_policies = jsonencode({
    Version = "2012-10-17"
    Statement = [{
      Effect    = "Allow"
      Principal = { AWS = "*" }
      Action    = "es:ESHttp*"
      Resource  = "arn:aws:es:${local.region}:${local.account}:domain/${local.prefix}/*"
    }]
  })
}

# ── DynamoDB ─────────────────────────────────────────────────────────────

locals {
  # Name => keys and indexes. Everything is text.
  tables = {
    "routes"           = { key = "link", sort = "switch", indexes = { "route-id-index" = "route_id" }, ttl = null }
    "certificates"     = { key = "hostname", sort = null, indexes = {}, ttl = null }
    "user-settings"    = { key = "user_id", sort = null, indexes = {}, ttl = null }
    "conversions"      = { key = "public_key", sort = null, indexes = {}, ttl = null }
    "stream-positions" = { key = "reader", sort = "item", indexes = {}, ttl = null }
    "domains"          = { key = "id", sort = null, indexes = { "owner_name-index" = "owner_name", "owner-index" = "owner_id" }, ttl = null }
    "routes-to-verify" = { key = "id", sort = null, indexes = { "owner-index" = "owner_id" }, ttl = null }
    "certificate-orders" = {
      key     = "order_id", sort = null, ttl = "expires_at_ttl"
      indexes = { "status-index" = "status_key", "domain-active-index" = "domain_active" }
    }
  }
}

resource "aws_dynamodb_table" "this" {
  for_each                    = local.tables
  name                        = "${local.prefix}-${each.key}"
  billing_mode                = "PAY_PER_REQUEST"
  hash_key                    = each.value.key
  range_key                   = each.value.sort
  deletion_protection_enabled = var.protected

  dynamic "attribute" {
    for_each = toset(compact(concat([each.value.key, each.value.sort], values(each.value.indexes))))
    content {
      name = attribute.key
      type = "S"
    }
  }

  dynamic "global_secondary_index" {
    for_each = each.value.indexes
    content {
      name            = global_secondary_index.key
      projection_type = "ALL"
      key_schema {
        attribute_name = global_secondary_index.value
        key_type       = "HASH"
      }
    }
  }

  dynamic "ttl" {
    for_each = each.value.ttl == null ? [] : [each.value.ttl]
    content {
      attribute_name = ttl.value
      enabled        = true
    }
  }

  # Restoring old positions of the readers would only store clicks twice.
  point_in_time_recovery {
    enabled = each.key != "stream-positions"
  }

  server_side_encryption {
    enabled = true
  }
}

# ── Kinesis ──────────────────────────────────────────────────────────────

resource "aws_kinesis_stream" "this" {
  for_each         = toset(["raw-clicks", "clicks", "conversions"])
  name             = "${local.prefix}-${each.key}"
  retention_period = 168 # how long analytics can be down without losing clicks
  shard_count      = var.kinesis_shards
  encryption_type  = "KMS"
  kms_key_id       = "alias/aws/kinesis"

  stream_mode_details {
    stream_mode = var.kinesis_shards == null ? "ON_DEMAND" : "PROVISIONED"
  }
}

# ── Cert Bot's Let's Encrypt account key ─────────────────────────────────

resource "aws_efs_file_system" "acme_account" {
  encrypted = true
  tags      = { Name = "${local.prefix}-acme-account" }
}

# Daily, kept for 35 days. Without the key, Cert Bot makes a new account, and
# orders it had started are lost.
resource "aws_efs_backup_policy" "acme_account" {
  file_system_id = aws_efs_file_system.acme_account.id
  backup_policy {
    status = "ENABLED"
  }
}

resource "aws_efs_mount_target" "acme_account" {
  count           = length(var.zones)
  file_system_id  = aws_efs_file_system.acme_account.id
  subnet_id       = module.backend.private_subnet_ids[count.index]
  security_groups = [local.groups["acme-account"]]
}

resource "aws_efs_access_point" "acme_account" {
  file_system_id = aws_efs_file_system.acme_account.id
  # Every access through this point is as this user, whatever the container's.
  posix_user {
    uid = 1000
    gid = 1000
  }
  root_directory {
    path = "/cert-bot"
    creation_info {
      owner_uid   = 1000
      owner_gid   = 1000
      permissions = "700"
    }
  }
}

resource "aws_efs_file_system_policy" "acme_account" {
  file_system_id = aws_efs_file_system.acme_account.id
  policy = jsonencode({
    Version = "2012-10-17"
    Statement = [{
      Effect    = "Allow"
      Principal = { AWS = module.identity["cert-bot"].task_role_arn }
      Action    = ["elasticfilesystem:ClientMount", "elasticfilesystem:ClientWrite"]
      Resource  = aws_efs_file_system.acme_account.arn
      Condition = {
        Bool         = { "aws:SecureTransport" = "true" }
        StringEquals = { "elasticfilesystem:AccessPointArn" = aws_efs_access_point.acme_account.arn }
      }
    }]
  })
}

# ── ClickHouse ───────────────────────────────────────────────────────────

resource "random_password" "clickhouse" {
  length  = 32
  special = false
}

resource "aws_secretsmanager_secret" "clickhouse" {
  name                    = "shortas/${var.environment}/clickhouse"
  recovery_window_in_days = local.secret_recovery_days
}

resource "aws_secretsmanager_secret_version" "clickhouse" {
  secret_id     = aws_secretsmanager_secret.clickhouse.id
  secret_string = random_password.clickhouse.result
}

resource "aws_route53_zone" "backend" {
  name = "stores.internal"
  vpc {
    vpc_id = module.backend.vpc_id
  }
}

resource "aws_route53_record" "clickhouse" {
  zone_id = aws_route53_zone.backend.zone_id
  name    = "clickhouse.stores.internal"
  type    = "A"
  ttl     = 30
  records = [module.clickhouse.private_ip]
}

module "clickhouse" {
  source             = "../clickhouse-server"
  name               = "${local.prefix}-clickhouse"
  instance_type      = var.sizes.clickhouse_instance
  volume_gb          = var.sizes.clickhouse_volume_gb
  zone               = var.zones[0]
  subnet_id          = module.backend.private_subnet_ids[0]
  security_group_id  = local.groups["clickhouse"]
  password_secret_id = aws_secretsmanager_secret.clickhouse.arn
  cold_bucket        = aws_s3_bucket.this["clickhouse-cold"].bucket
  backup_bucket      = aws_s3_bucket.this["clickhouse-backups"].bucket
}
