# Alarms of the services. Here and not in the platform, because without
# services they would all go off.

locals {
  readers = { "click-tracker" = "tracker", "click-aggregator" = "aggregator", "conversion-attributor" = "conversion" }

  # What the metrics containers send: about 20 metrics, because each is billed.
  # Only the service becomes a dimension; values of other labels are added up.
  metrics = {
    "click-router" = { port = 9092, names = [
      "clicks_dropped_total", "clicks_publish_retries_total", "conversion_publish_failures_total",
      "flow_router_requests_total", "flow_router_requests_error_total",
    ] }
    "click-tracker" = { port = 9093, names = [
      "tracker_stream_active", "tracker_stream_lag_seconds", "tracker_stream_errors_total",
      "tracker_clicks_total", "tracker_unreadable_total", "tracker_publish_retries_total",
    ] }
    "click-aggregator" = { port = 9090, names = [
      "aggregator_stream_active", "aggregator_stream_lag_seconds", "aggregator_stream_errors_total",
      "aggregator_clicks_processed_total", "aggregator_unreadable_total", "aggregator_insert_retries_total",
    ] }
    "conversion-attributor" = { port = 9095, names = [
      "conversion_stream_active", "conversion_stream_lag_seconds", "conversion_stream_errors_total",
      "conversion_records_total", "conversion_errors_total",
    ] }
  }

  alarms = merge(
    { for name in keys(local.running) : "${name}-tasks" => {
      about   = "Fewer tasks of ${name} run than should, for 5 minutes."
      runbook = "Service unstable"
      metrics = {
        wanted  = { namespace = "ECS/ContainerInsights", name = "DesiredTaskCount", dimensions = { ClusterName = local.cluster, ServiceName = name }, stat = "Minimum" }
        running = { namespace = "ECS/ContainerInsights", name = "RunningTaskCount", dimensions = { ClusterName = local.cluster, ServiceName = name }, stat = "Maximum" }
      }
      expression = "FILL(wanted,1)-FILL(running,0)"
      above      = 0, periods = 5, silence = "problem"
    } },
    { for name, prefix in local.readers : "${name}-stopped" => {
      about      = "${name} hasn't read its stream for 5 minutes. What arrives is kept for 7 days."
      runbook    = "Reader stopped"
      metrics    = { m = { namespace = local.p.metrics_namespace, name = "${prefix}_stream_active", dimensions = { Service = name }, stat = "Maximum" } }
      expression = "FILL(m,0)"
      below      = 1, periods = 5, silence = "problem"
    } },
    { for name, prefix in local.readers : "${name}-behind" => {
      about   = "${name} is more than 5 minutes behind its stream, so statistics are old."
      runbook = "Reader behind"
      metrics = { m = { namespace = local.p.metrics_namespace, name = "${prefix}_stream_lag_seconds", dimensions = { Service = name }, stat = "Maximum" } }
      above   = 300, periods = 3
    } },
    {
      "clicks-dropped" = {
        about   = "Click Router dropped clicks, because Kinesis didn't take them fast enough. They are lost; visitors were still redirected."
        runbook = "Clicks dropped"
        metrics = { m = { namespace = local.p.metrics_namespace, name = "clicks_dropped_total", dimensions = { Service = "click-router" }, stat = "Sum" } }
        above   = 0
      }
      # A failed insert is tried again after up to 30 seconds, so a minute can
      # have none while nothing is stored.
      "clicks-not-stored" = {
        about   = "Click Aggregator can't store clicks in ClickHouse and keeps trying."
        runbook = "Clicks not stored"
        metrics = { m = { namespace = local.p.metrics_namespace, name = "aggregator_insert_retries_total", dimensions = { Service = "click-aggregator" }, stat = "Sum" } }
        above   = 0, periods = 4, of = 8
      }
    },
  )
  cluster = split("/", local.p.cluster_arn)[1]
}

# The names start with "services-": releases may only change those.
module "alarms" {
  source    = "../alarms"
  prefix    = "shortas-${local.p.environment}-services"
  topic_arn = local.p.alarm_topic
  alarms    = local.alarms
}
