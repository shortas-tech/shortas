# One ECS service on Fargate, running under its own identity.

variable "name" {
  type = string
}

variable "environment" {
  type = string
}

variable "region" {
  type = string
}

variable "cluster_arn" {
  type = string
}

variable "image" {
  type = string
}

variable "identity" {
  description = "Outputs of modules/identity."
  type        = any
}

variable "external_secrets" {
  description = "Secrets entered by hand: ARN and names."
  type        = list(object({ arn = string, names = list(string) }))
  default     = []
}

variable "subnet_ids" {
  type = list(string)
}

variable "cpu" {
  type = number
}

variable "memory" {
  type = number
}

variable "command" {
  description = "Replaces the image's. Null keeps it."
  type        = list(string)
  default     = null
}

variable "settings" {
  description = "Environment variables that aren't secret."
  type        = map(string)
}

variable "ports" {
  type    = list(number)
  default = []
}

variable "health_command" {
  description = "Run in the container. Null when the image has no way to tell."
  type        = string
  default     = null
}

variable "start_seconds" {
  description = "How long the service may take to become healthy."
  type        = number
  default     = 60
}

variable "stop_seconds" {
  description = "How long it may take to finish its work when stopped."
  type        = number
  default     = 30
}

variable "count_min" {
  type = number
}

variable "count_max" {
  type = number
}

variable "single" {
  description = "Never run two at once: the old task stops before the new one starts."
  type        = bool
  default     = false
}

variable "spot" {
  type    = bool
  default = false
}

variable "allow_exec" {
  type    = bool
  default = false
}

variable "target_groups" {
  description = "Load balancer target groups by container port."
  type        = map(string)
  default     = {}
}

variable "namespace" {
  description = "Private DNS namespace to be found in as <name>.<namespace>. Null for none."
  type        = object({ id = string })
  default     = null
}

variable "volume" {
  description = "An EFS access point mounted at `path`."
  type        = object({ file_system_id = string, access_point_id = string, path = string })
  default     = null
}

variable "metrics" {
  description = "Send these of the service's Prometheus metrics to CloudWatch, through a container beside it. Null for none."
  type = object({
    port      = number
    names     = list(string)
    image     = string
    log_group = string
    namespace = string
  })
  default = null
}

locals {
  secrets = merge(concat(
    [{ for name in var.identity.secret_names : name => "${var.identity.secret_arn}:${name}::" }],
    [for secret in var.external_secrets : { for name in secret.names : name => "${secret.arn}:${name}::" }],
  )...)
  scales = var.count_max > var.count_min

  # CloudWatch turns counters into their increase per minute. The only
  # dimension is the service, so each name is one billed metric.
  metrics_container = var.metrics == null ? [] : [{
    name           = "metrics"
    image          = var.metrics.image
    essential      = false # the service matters more than its metrics
    restartPolicy  = { enabled = true }
    memory         = 128
    portMappings   = []
    mountPoints    = []
    systemControls = []
    volumesFrom    = []
    environment = [
      { name = "CW_CONFIG_CONTENT", value = jsonencode({
        agent = { region = var.region, omit_hostname = true }
        logs = { metrics_collected = { prometheus = {
          cluster_name           = split("/", var.cluster_arn)[1]
          log_group_name         = var.metrics.log_group
          prometheus_config_path = "env:PROMETHEUS_CONFIG_CONTENT"
          emf_processor = {
            metric_namespace         = var.metrics.namespace
            metric_declaration_dedup = true
            metric_declaration = [{
              source_labels = ["Service"], label_matcher = "^.+$", dimensions = [["Service"]], metric_selectors = ["^.+$"]
            }]
          }
        } } }
      }) },
      { name = "PROMETHEUS_CONFIG_CONTENT", value = jsonencode({
        global = { scrape_interval = "60s", scrape_timeout = "10s" }
        scrape_configs = [{
          job_name       = var.name
          static_configs = [{ targets = ["127.0.0.1:${var.metrics.port}"], labels = { Service = var.name } }]
          # Dropped here, or the agent would still write them to the log.
          metric_relabel_configs = [{ source_labels = ["__name__"], regex = join("|", var.metrics.names), action = "keep" }]
        }]
      }) },
    ]
    logConfiguration = {
      logDriver = "awslogs"
      options = {
        "awslogs-group"         = var.identity.log_group
        "awslogs-region"        = var.region
        "awslogs-stream-prefix" = "metrics"
      }
    }
  }]
}

resource "aws_ecs_task_definition" "this" {
  family                   = "shortas-${var.environment}-${var.name}"
  requires_compatibilities = ["FARGATE"]
  network_mode             = "awsvpc"
  cpu                      = var.cpu
  memory                   = var.memory
  task_role_arn            = var.identity.task_role_arn
  execution_role_arn       = var.identity.start_role_arn

  container_definitions = jsonencode(concat([merge({
    name         = var.name
    image        = var.image
    essential    = true
    stopTimeout  = var.stop_seconds
    portMappings = [for port in var.ports : { containerPort = port, protocol = "tcp" }]
    environment  = [for name, value in var.settings : { name = name, value = value }]
    secrets      = [for name, from in local.secrets : { name = name, valueFrom = from }]
    mountPoints  = var.volume == null ? [] : [{ sourceVolume = "data", containerPath = var.volume.path, readOnly = false }]
    logConfiguration = {
      logDriver = "awslogs"
      options = {
        "awslogs-group"         = var.identity.log_group
        "awslogs-region"        = var.region
        "awslogs-stream-prefix" = "task"
      }
    }
    linuxParameters = { initProcessEnabled = true }
    }, var.command == null ? {} : { command = var.command },
    var.health_command == null ? {} : { healthCheck = {
      command     = ["CMD-SHELL", var.health_command]
      interval    = 30
      timeout     = 5
      retries     = 3
      startPeriod = min(var.start_seconds, 300)
  } })], local.metrics_container))

  dynamic "volume" {
    for_each = var.volume == null ? [] : [var.volume]
    content {
      name = "data"
      efs_volume_configuration {
        file_system_id     = volume.value.file_system_id
        transit_encryption = "ENABLED"
        authorization_config {
          access_point_id = volume.value.access_point_id
          iam             = "ENABLED"
        }
      }
    }
  }
}

resource "aws_service_discovery_service" "this" {
  count = var.namespace == null ? 0 : 1
  name  = var.name
  dns_config {
    namespace_id = var.namespace.id
    dns_records {
      type = "A"
      ttl  = 10
    }
  }
}

resource "aws_ecs_service" "this" {
  name                   = var.name
  cluster                = var.cluster_arn
  task_definition        = aws_ecs_task_definition.this.arn
  desired_count          = var.count_min
  enable_execute_command = var.allow_exec
  propagate_tags         = "SERVICE"

  # A release that doesn't become healthy goes back to the previous one.
  deployment_minimum_healthy_percent = var.single ? 0 : 100
  deployment_maximum_percent         = var.single ? 100 : 200
  deployment_circuit_breaker {
    enable   = true
    rollback = true
  }
  health_check_grace_period_seconds = length(var.target_groups) > 0 ? var.start_seconds : null

  capacity_provider_strategy {
    capacity_provider = var.spot ? "FARGATE_SPOT" : "FARGATE"
    weight            = 1
  }

  network_configuration {
    subnets          = var.subnet_ids
    security_groups  = [var.identity.security_group_id]
    assign_public_ip = false
  }

  dynamic "load_balancer" {
    for_each = var.target_groups
    content {
      container_name   = var.name
      container_port   = tonumber(load_balancer.key)
      target_group_arn = load_balancer.value
    }
  }

  dynamic "service_registries" {
    for_each = aws_service_discovery_service.this
    content {
      registry_arn = service_registries.value.arn
    }
  }

  lifecycle {
    ignore_changes = [desired_count] # changed by scaling
  }
}

resource "aws_appautoscaling_target" "this" {
  count              = local.scales ? 1 : 0
  service_namespace  = "ecs"
  scalable_dimension = "ecs:service:DesiredCount"
  resource_id        = "service/${split("/", var.cluster_arn)[1]}/${aws_ecs_service.this.name}"
  min_capacity       = var.count_min
  max_capacity       = var.count_max
}

resource "aws_appautoscaling_policy" "cpu" {
  count              = local.scales ? 1 : 0
  name               = "cpu"
  policy_type        = "TargetTrackingScaling"
  service_namespace  = aws_appautoscaling_target.this[0].service_namespace
  scalable_dimension = aws_appautoscaling_target.this[0].scalable_dimension
  resource_id        = aws_appautoscaling_target.this[0].resource_id
  target_tracking_scaling_policy_configuration {
    target_value = 60
    predefined_metric_specification {
      predefined_metric_type = "ECSServiceAverageCPUUtilization"
    }
  }
}

output "service_name" {
  value = aws_ecs_service.this.name
}

output "task_definition" {
  value = aws_ecs_task_definition.this.arn
}

output "variables" {
  description = "Every variable the container gets."
  value       = concat(keys(var.settings), keys(local.secrets))
}

output "settings" {
  value = var.settings
}

output "security_group_ids" {
  value = aws_ecs_service.this.network_configuration[0].security_groups
}
