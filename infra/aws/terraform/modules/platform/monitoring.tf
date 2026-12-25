# Alarms of everything in this module, where they are sent, and the dashboard.
# Alarms of the ECS services are in modules/services.

# Who gets the alarms is entered by hand, so that no address is in this public
# repository: see "Alarms" in the README.
resource "aws_sns_topic" "alarms" {
  name = "${local.prefix}-alarms"
}

# What the metrics containers send. CloudWatch makes the metrics from it.
resource "aws_cloudwatch_log_group" "metrics" {
  name              = "/shortas/${var.environment}/metrics"
  retention_in_days = 3
}

# ── Checks from the internet ─────────────────────────────────────────────
# Their metrics are only in us-east-1, which is where everything else is.

locals {
  checked_urls = merge(
    var.publish_dns ? { api = "https://api.${var.domain}/health/live", dashboard = "https://app.${var.domain}/" } : {},
    var.test_link == "" ? {} : { link = var.test_link },
  )
}

resource "aws_route53_health_check" "url" {
  for_each          = local.checked_urls
  type              = "HTTPS"
  fqdn              = regex("^https://([^/]+)", each.value)[0]
  port              = 443
  resource_path     = regex("^https://[^/]+(/.*)$", each.value)[0]
  request_interval  = 30
  failure_threshold = 3
  tags              = { Name = "${local.prefix}-${each.key}" }
}

# Customers' domains point at every one of them.
resource "aws_route53_health_check" "router" {
  for_each          = aws_eip.router
  type              = "TCP"
  ip_address        = each.value.public_ip
  port              = 443
  request_interval  = 30
  failure_threshold = 3
  tags              = { Name = "${local.prefix}-router-${each.key}" }
}

# ── Certificates ─────────────────────────────────────────────────────────
# Cert Bot has no metrics, so its log lines are counted.

resource "aws_cloudwatch_log_metric_filter" "certificates" {
  for_each = {
    "certificate-orders-failed" = "Certificate order failed"
    "certificates-expiring"     = "Certificate expires soon"
  }
  name           = each.key
  log_group_name = module.identity["cert-bot"].log_group
  pattern        = "\"${each.value}\""
  metric_transformation {
    namespace = local.metrics_namespace
    name      = each.key
    value     = "1"
  }
}

# ── Alarms ───────────────────────────────────────────────────────────────

locals {
  metrics_namespace = "Shortas/${var.environment}"

  # Aurora's own limit: about 200 per capacity unit, from the largest
  # capacity, and at most 2,000 when the smallest is half a unit.
  database_connections = min(200 * var.sizes.database_max_capacity, var.sizes.database_min_capacity <= 0.5 ? 2000 : 5000)

  database_instances = [for i in range(var.highly_available ? 2 : 1) : "${local.prefix}-${i + 1}"]
  cache_nodes        = [for i in range(var.highly_available ? 2 : 1) : "${local.prefix}-00${i + 1}"]

  broker     = { Broker = local.prefix }
  search     = { DomainName = local.prefix, ClientId = local.account }
  clickhouse = { InstanceId = module.clickhouse.instance_id }

  alarms = merge(
    { for name, check in merge(aws_route53_health_check.url, { for zone, check in aws_route53_health_check.router : "router-${zone}" => check }) : "address-${name}" => {
      about   = "A public address doesn't answer: ${name}."
      runbook = "Public address down"
      metrics = { m = { namespace = "AWS/Route53", name = "HealthCheckStatus", dimensions = { HealthCheckId = check.id }, stat = "Minimum" } }
      below   = 1, periods = 3, silence = "unknown"
    } },
    {
      "api-errors" = {
        about   = "More than 5% of the requests to the Management API fail with a server error."
        runbook = "API errors"
        metrics = {
          requests = { namespace = "AWS/ApplicationELB", name = "RequestCount", dimensions = { LoadBalancer = aws_lb.api.arn_suffix }, stat = "Sum" }
          api      = { namespace = "AWS/ApplicationELB", name = "HTTPCode_Target_5XX_Count", dimensions = { LoadBalancer = aws_lb.api.arn_suffix }, stat = "Sum" }
          balancer = { namespace = "AWS/ApplicationELB", name = "HTTPCode_ELB_5XX_Count", dimensions = { LoadBalancer = aws_lb.api.arn_suffix }, stat = "Sum" }
        }
        # A few errors at night aren't 5% of anything worth waking up for.
        expression = "IF(FILL(api,0)+FILL(balancer,0) >= 5, 100*(FILL(api,0)+FILL(balancer,0))/requests, 0)"
        above      = 5, minutes = 5
      }
    },
    { for id in local.database_instances : "database-capacity-${id}" => {
      about   = "PostgreSQL uses more than 90% of its largest capacity, so it is about to become slow."
      runbook = "Database near its limits"
      metrics = { m = { namespace = "AWS/RDS", name = "ACUUtilization", dimensions = { DBInstanceIdentifier = id }, stat = "Average" } }
      above   = 90, periods = 5
    } },
    { for id in local.database_instances : "database-connections-${id}" => {
      about   = "PostgreSQL has more than 80% of the connections it accepts."
      runbook = "Database near its limits"
      metrics = { m = { namespace = "AWS/RDS", name = "DatabaseConnections", dimensions = { DBInstanceIdentifier = id }, stat = "Maximum" } }
      above   = floor(0.8 * local.database_connections), periods = 5
    } },
    { for id in local.cache_nodes : "cache-memory-${id}" => {
      about   = "Redis uses more than 80% of its memory. When it is full, it drops visitors' sessions."
      runbook = "Redis near its limits"
      metrics = { m = { namespace = "AWS/ElastiCache", name = "DatabaseMemoryUsagePercentage", dimensions = { CacheClusterId = id }, stat = "Maximum" } }
      above   = 80, periods = 5
    } },
    { for id in local.cache_nodes : "cache-cpu-${id}" => {
      about   = "Redis uses more than 80% of the one processor it can use."
      runbook = "Redis near its limits"
      metrics = { m = { namespace = "AWS/ElastiCache", name = "EngineCPUUtilization", dimensions = { CacheClusterId = id }, stat = "Average" } }
      above   = 80, periods = 5
    } },
    {
      "broker-memory" = {
        about   = "RabbitMQ uses more than 80% of its memory limit. At the limit it stops accepting messages."
        runbook = "RabbitMQ near its limits"
        metrics = {
          used  = { namespace = "AWS/AmazonMQ", name = "RabbitMQMemUsed", dimensions = local.broker, stat = "Maximum" }
          limit = { namespace = "AWS/AmazonMQ", name = "RabbitMQMemLimit", dimensions = local.broker, stat = "Minimum" }
        }
        expression = "100*used/limit"
        above      = 80, periods = 5
      }
      "broker-disk" = {
        about   = "RabbitMQ's free disk space is less than twice its limit. At the limit it stops accepting messages."
        runbook = "RabbitMQ near its limits"
        metrics = {
          free  = { namespace = "AWS/AmazonMQ", name = "RabbitMQDiskFree", dimensions = local.broker, stat = "Minimum" }
          limit = { namespace = "AWS/AmazonMQ", name = "RabbitMQDiskFreeLimit", dimensions = local.broker, stat = "Maximum" }
        }
        expression = "free/limit"
        below      = 2, periods = 5
      }
      # RabbitMQ 4 no longer reports queues to CloudWatch: find another way
      # before updating the broker.
      "notifications-stuck" = {
        about   = "Notifications couldn't be sent after several attempts, and wait in the queue notifications.dead."
        runbook = "Notifications stuck"
        metrics = { m = { namespace = "AWS/AmazonMQ", name = "MessageCount", dimensions = merge(local.broker, { VirtualHost = "/", Queue = "notifications.dead" }), stat = "Maximum" } }
        above   = 0
      }
      "search-disk" = {
        about   = "Less than 20% of OpenSearch's disk is free. When it is full, routes can't be saved to the search."
        runbook = "OpenSearch near its limits"
        metrics = { m = { namespace = "AWS/ES", name = "FreeStorageSpace", dimensions = local.search, stat = "Minimum" } }
        below   = var.sizes.search_volume_gb * 1024 * 0.2, periods = 5
      }
      "search-red" = {
        about   = "OpenSearch has lost part of its data, or is still recovering it."
        runbook = "OpenSearch near its limits"
        metrics = { m = { namespace = "AWS/ES", name = "ClusterStatus.red", dimensions = local.search, stat = "Maximum" } }
        above   = 0, periods = 5
      }
      "clickhouse-down" = {
        about      = "ClickHouse's instance fails AWS's checks, or doesn't run. Clicks wait in Kinesis."
        runbook    = "ClickHouse down"
        metrics    = { m = { namespace = "AWS/EC2", name = "StatusCheckFailed", dimensions = local.clickhouse, stat = "Maximum" } }
        expression = "FILL(m,1)"
        above      = 0, periods = 5, silence = "problem"
      }
      "clickhouse-disk" = {
        about   = "ClickHouse's disk is more than 80% full. When it is full, clicks can't be stored."
        runbook = "ClickHouse near its limits"
        metrics = { m = { namespace = "Shortas/ClickHouse", name = "disk_used_percent", dimensions = local.clickhouse, stat = "Maximum" } }
        above   = 80, periods = 5
      }
      "clickhouse-memory" = {
        about   = "ClickHouse's instance uses more than 90% of its memory."
        runbook = "ClickHouse near its limits"
        metrics = { m = { namespace = "Shortas/ClickHouse", name = "mem_used_percent", dimensions = local.clickhouse, stat = "Average" } }
        above   = 90, periods = 5
      }
      # The instance reports the age every hour.
      "backup-overdue" = {
        about   = "ClickHouse's last successful backup is more than 26 hours old, or its age isn't reported."
        runbook = "Backup overdue"
        metrics = { m = { namespace = "Shortas/ClickHouse", name = "backup_age_hours", dimensions = { Name = "${local.prefix}-clickhouse" }, stat = "Maximum" } }
        # Three hours in a row: the newest hour can be empty for a moment.
        expression = "FILL(m,99)"
        above      = 25, minutes = 60, periods = 3, silence = "problem"
      }
      "certificate-failed" = {
        about   = "Let's Encrypt didn't issue a certificate for a domain, and Cert Bot gave up."
        runbook = "Certificate failures"
        metrics = { m = { namespace = local.metrics_namespace, name = "certificate-orders-failed", dimensions = {}, stat = "Sum" } }
        above   = 0, minutes = 5
      }
      # Cert Bot looks once a day.
      "certificate-expiring" = {
        about   = "A certificate expires within 14 days. Cert Bot should have renewed it 30 days before."
        runbook = "Certificate failures"
        metrics = { m = { namespace = local.metrics_namespace, name = "certificates-expiring", dimensions = {}, stat = "Sum" } }
        above   = 0, minutes = 1440
      }
    },
  )
}

module "alarms" {
  source    = "../alarms"
  prefix    = local.prefix
  topic_arn = aws_sns_topic.alarms.arn
  alarms    = local.alarms
}

# ── Dashboard ────────────────────────────────────────────────────────────

locals {
  readers = { "click-tracker" = "tracker", "click-aggregator" = "aggregator", "conversion-attributor" = "conversion" }

  # Title => lines, as CloudWatch wants them, and how to sum up a minute.
  charts = [
    { title = "Redirects per minute", stat = "Sum", lines = [
      [local.metrics_namespace, "flow_router_requests_total", "Service", "click-router", { label = "all" }],
      [local.metrics_namespace, "flow_router_requests_error_total", "Service", "click-router", { label = "failed" }],
    ] },
    { title = "Clicks lost or late to Kinesis", stat = "Sum", lines = [
      [local.metrics_namespace, "clicks_dropped_total", "Service", "click-router", { label = "dropped", color = "#d62728" }],
      [local.metrics_namespace, "clicks_publish_retries_total", "Service", "click-router", { label = "batches sent again" }],
      ["AWS/Kinesis", "WriteProvisionedThroughputExceeded", "StreamName", aws_kinesis_stream.this["raw-clicks"].name, { label = "refused by Kinesis" }],
    ] },
    { title = "Readers: seconds behind", stat = "Maximum", lines = [for service, prefix in local.readers :
      [local.metrics_namespace, "${prefix}_stream_lag_seconds", "Service", service, { label = service }]
    ] },
    { title = "Clicks per minute", stat = "Sum", lines = [
      ["AWS/Kinesis", "IncomingRecords", "StreamName", aws_kinesis_stream.this["raw-clicks"].name, { label = "received" }],
      [local.metrics_namespace, "tracker_clicks_total", "Service", "click-tracker", { label = "read by Click Tracker" }],
      [local.metrics_namespace, "aggregator_clicks_processed_total", "Service", "click-aggregator", { label = "read by Click Aggregator" }],
    ] },
    { title = "Running tasks", stat = "Minimum", lines = [for service in local.services :
      ["ECS/ContainerInsights", "RunningTaskCount", "ClusterName", local.prefix, "ServiceName", service, { label = service }] if service != "db-setup"
    ] },
    { title = "CPU of services, %", stat = "Average", lines = [for service in local.services :
      ["AWS/ECS", "CPUUtilization", "ClusterName", local.prefix, "ServiceName", service, { label = service }] if service != "db-setup"
    ] },
    { title = "Management API per minute", stat = "Sum", lines = [
      ["AWS/ApplicationELB", "RequestCount", "LoadBalancer", aws_lb.api.arn_suffix, { label = "requests" }],
      ["AWS/ApplicationELB", "HTTPCode_Target_5XX_Count", "LoadBalancer", aws_lb.api.arn_suffix, { label = "server errors", color = "#d62728" }],
    ] },
    { title = "Management API: slowest 1%, seconds", stat = "p99", lines = [
      ["AWS/ApplicationELB", "TargetResponseTime", "LoadBalancer", aws_lb.api.arn_suffix, { label = "answer time" }],
    ] },
    { title = "PostgreSQL: % of largest capacity", stat = "Average", lines = [for id in local.database_instances :
      ["AWS/RDS", "ACUUtilization", "DBInstanceIdentifier", id, { label = id }]
    ] },
    { title = "Redis: % of memory", stat = "Maximum", lines = [for id in local.cache_nodes :
      ["AWS/ElastiCache", "DatabaseMemoryUsagePercentage", "CacheClusterId", id, { label = id }]
    ] },
    { title = "ClickHouse, %", stat = "Average", lines = [
      ["AWS/EC2", "CPUUtilization", "InstanceId", module.clickhouse.instance_id, { label = "CPU" }],
      ["Shortas/ClickHouse", "mem_used_percent", "InstanceId", module.clickhouse.instance_id, { label = "memory" }],
      ["Shortas/ClickHouse", "disk_used_percent", "InstanceId", module.clickhouse.instance_id, { label = "disk" }],
    ] },
    { title = "RabbitMQ: waiting messages", stat = "Maximum", lines = [
      ["AWS/AmazonMQ", "MessageCount", "Broker", local.prefix, { label = "all queues" }],
      ["AWS/AmazonMQ", "MessageCount", "Broker", local.prefix, "VirtualHost", "/", "Queue", "notifications.dead", { label = "notifications given up", color = "#d62728" }],
    ] },
  ]
}

resource "aws_cloudwatch_dashboard" "this" {
  dashboard_name = local.prefix
  dashboard_body = jsonencode({ widgets = concat(
    [{
      type = "alarm", x = 0, y = 0, width = 24, height = 4
      properties = {
        title = "Alarms of stores and addresses"
        # In the order of their names, so a plan shows only real changes.
        alarms = [for name in sort(keys(local.alarms)) : "arn:aws:cloudwatch:${local.region}:${local.account}:alarm:${local.prefix}-${name}"]
      }
    }],
    [for i, chart in local.charts : {
      type       = "metric", x = 12 * (i % 2), y = 4 + 6 * floor(i / 2), width = 12, height = 6
      properties = { title = chart.title, region = local.region, view = "timeSeries", stat = chart.stat, period = 60, metrics = chart.lines }
    }],
  ) })
}

output "alarm_topic" {
  description = "Subscribe to it to get the alarms."
  value       = aws_sns_topic.alarms.arn
}
