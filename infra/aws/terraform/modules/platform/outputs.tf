# What modules/services needs, and what operators look up.

locals {
  for_releases = {
    environment = var.environment
    region      = local.region
    domain      = var.domain
    publish_dns = var.publish_dns
    allow_exec  = var.allow_exec

    cluster_arn = aws_ecs_cluster.this.arn
    namespaces  = { for name, namespace in aws_service_discovery_private_dns_namespace.this : name => namespace.id }
    db_setup    = local.db_setup

    alarm_topic       = aws_sns_topic.alarms.arn
    metrics_log_group = aws_cloudwatch_log_group.metrics.name
    metrics_namespace = local.metrics_namespace

    sites = { for name, site in module.site : name => { bucket = site.bucket, distribution = site.distribution_id } }

    front_vpc_id            = module.front.vpc_id
    front_private_subnets   = module.front.private_subnet_ids
    front_isolated_subnets  = module.front.isolated_subnet_ids
    backend_vpc_id          = module.backend.vpc_id
    backend_private_subnets = module.backend.private_subnet_ids

    identities = { for name, identity in module.identity : name => {
      security_group_id = identity.security_group_id
      task_role_arn     = identity.task_role_arn
      start_role_arn    = identity.start_role_arn
      log_group         = identity.log_group
      secret_arn        = try(aws_secretsmanager_secret.service[name].arn, null)
      secret_names      = lookup(local.secret_names, name, [])
    } }
    external_secrets = { for name, secret in local.external_secrets : name => {
      arn = aws_secretsmanager_secret.external[name].arn, used_by = secret.used_by, names = secret.names
    } }

    repositories     = { for name, repository in aws_ecr_repository.this : name => repository.repository_url }
    tables           = { for name, table in aws_dynamodb_table.this : name => table.name }
    streams          = { for name, stream in aws_kinesis_stream.this : name => stream.name }
    images_bucket    = aws_s3_bucket.this["images"].bucket
    templates_bucket = aws_s3_bucket.this["templates"].bucket

    router_target_groups       = { for port, group in aws_lb_target_group.router : port => group.arn }
    api_target_group           = aws_lb_target_group.api.arn
    internal_api_target_groups = { for name, group in aws_lb_target_group.internal_api : name => group.arn }
    internal_apis_url          = "http://${aws_route53_record.internal_apis.name}"

    router_addresses = [for zone in var.zones : aws_eip.router[zone].public_ip]
    shared_domains   = var.shared_domains
    email_from       = var.email_from
    billing_enabled  = var.billing_enabled
    terms_version    = var.terms_version

    clickhouse_url = "http://${aws_route53_record.clickhouse.name}:8123"
    search_url     = "https://${aws_opensearch_domain.this.endpoint}"
    database_host  = aws_rds_cluster.this.endpoint
    database_users = local.database_users

    cognito_issuer  = local.cognito_issuer
    cognito_login   = local.cognito_login
    cognito_clients = [for client in aws_cognito_user_pool_client.app : client.id]

    acme_account = { file_system_id = aws_efs_file_system.acme_account.id, access_point_id = aws_efs_access_point.acme_account.id }
  }
}

output "platform" {
  description = "Input of modules/services."
  value       = local.for_releases
}

output "router_addresses" {
  description = "Point link domains' A records at these."
  value       = [for zone in var.zones : aws_eip.router[zone].public_ip]
}

output "database_admin_secret_arn" {
  description = "For creating the services' PostgreSQL users."
  value       = aws_rds_cluster.this.master_user_secret[0].secret_arn
}

output "site_buckets" {
  value = { for name, site in module.site : name => site.bucket }
}

output "site_distributions" {
  value = { for name, site in module.site : name => site.distribution_id }
}

output "templates_bucket" {
  value = aws_s3_bucket.this["templates"].bucket
}

output "clickhouse_instance_id" {
  value = module.clickhouse.instance_id
}

output "connections" {
  description = "Ports the front can reach in the backend, and which services may."
  value       = { for target, link in local.front_to_backend : target => { port = link.port, from = link.from } }
}

output "cognito_user_pool_id" {
  description = "For infra/aws/scripts/grant-admins.sh."
  value       = aws_cognito_user_pool.this.id
}
