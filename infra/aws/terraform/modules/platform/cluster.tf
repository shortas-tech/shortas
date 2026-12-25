# Where services run, and how they find each other. Here and not with the
# services, because a release prepares the databases before it touches those.

# Made here, or AWS would make it itself. The metrics are taken from it at once.
resource "aws_cloudwatch_log_group" "cluster" {
  name              = "/aws/ecs/containerinsights/${local.prefix}/performance"
  retention_in_days = 3
}

resource "aws_ecs_cluster" "this" {
  name = local.prefix
  setting {
    name  = "containerInsights"
    value = "enabled"
  }
  depends_on = [aws_cloudwatch_log_group.cluster]
}

resource "aws_ecs_cluster_capacity_providers" "this" {
  cluster_name       = aws_ecs_cluster.this.name
  capacity_providers = ["FARGATE", "FARGATE_SPOT"]
}

resource "aws_service_discovery_private_dns_namespace" "this" {
  for_each = { front = module.front.vpc_id, backend = module.backend.vpc_id }
  name     = "${each.key}.internal"
  vpc      = each.value
}
