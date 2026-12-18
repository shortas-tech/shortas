output "vpc_id" {
  description = "VPC ID"
  value       = module.vpc.vpc_id
}

output "alb_dns_name" {
  description = "Public ALB DNS name"
  value       = module.alb.public_alb_dns_name
}

output "ecr_repository_urls" {
  description = "ECR repository URLs"
  value       = module.ecr.repository_urls
}

output "rds_endpoint" {
  description = "RDS cluster endpoint"
  value       = module.rds.cluster_endpoint
}

output "rds_reader_endpoint" {
  description = "RDS cluster reader endpoint"
  value       = module.rds.cluster_reader_endpoint
}

output "redis_endpoint" {
  description = "ElastiCache Redis endpoint"
  value       = module.elasticache.primary_endpoint
}

output "redis_reader_endpoint" {
  description = "ElastiCache Redis reader endpoint"
  value       = module.elasticache.reader_endpoint
}

output "rabbitmq_endpoint" {
  description = "Amazon MQ RabbitMQ endpoint"
  value       = module.amazon_mq.primary_amqp_endpoint
}

output "clickhouse_endpoint" {
  description = "ClickHouse HTTP endpoint"
  value       = module.clickhouse.http_endpoint
}

output "opensearch_endpoint" {
  description = "OpenSearch domain URL (api's APP__ELASTICSEARCH__URL)"
  value       = module.opensearch.url
}

output "s3_route_images_bucket" {
  description = "S3 bucket for route images"
  value       = module.s3.route_images_bucket_name
}

output "s3_route_images_url" {
  description = "S3 URL for route images"
  value       = module.s3.route_images_bucket_url
}

output "ecs_cluster_name" {
  description = "ECS cluster name"
  value       = module.ecs.cluster_name
}

output "service_discovery_namespace" {
  description = "Service discovery namespace"
  value       = module.ecs.service_discovery_namespace_name
}

output "dynamodb_tables" {
  description = "DynamoDB table names"
  value = {
    routes           = module.dynamodb.routes_table_name
    encryption       = module.dynamodb.routes_encryption_table_name
    hostname_mapping = module.dynamodb.hostname_mapping_table_name
    user_settings    = module.dynamodb.user_settings_table_name
  }
}

output "cloudwatch_dashboard_url" {
  description = "CloudWatch dashboard URL"
  value       = "https://${var.region}.console.aws.amazon.com/cloudwatch/home?region=${var.region}#dashboards:name=${local.environment}-shortas-dashboard"
}

output "sns_alarm_topic_arn" {
  description = "SNS topic ARN for alarms"
  value       = module.cloudwatch.sns_topic_arn
}

# Cognito outputs
output "cognito_user_pool_id" {
  description = "Cognito User Pool ID"
  value       = module.cognito.user_pool_id
}

output "cognito_user_pool_endpoint" {
  description = "Cognito User Pool endpoint"
  value       = module.cognito.user_pool_endpoint
}

output "cognito_hosted_ui_url" {
  description = "Cognito Hosted UI URL"
  value       = module.cognito.hosted_ui_url
}

output "cognito_dashboard_client_id" {
  description = "Cognito dashboard app client ID"
  value       = module.cognito.dashboard_client_id
}

output "cognito_admin_client_id" {
  description = "Cognito admin panel app client ID"
  value       = module.cognito.admin_client_id
}

output "cognito_issuer_url" {
  description = "Cognito OIDC issuer URL"
  value       = module.cognito.issuer_url
}

output "cognito_jwks_url" {
  description = "Cognito JWKS URL for token validation"
  value       = module.cognito.jwks_url
}
