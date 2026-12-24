output "platform" {
  value = module.platform.platform
}

output "router_addresses" {
  value = module.platform.router_addresses
}

output "database_admin_secret_arn" {
  value = module.platform.database_admin_secret_arn
}

output "site_buckets" {
  value = module.platform.site_buckets
}

output "site_distributions" {
  value = module.platform.site_distributions
}

output "templates_bucket" {
  value = module.platform.templates_bucket
}

output "clickhouse_instance_id" {
  value = module.platform.clickhouse_instance_id
}

output "cognito_user_pool_id" {
  value = module.platform.cognito_user_pool_id
}
