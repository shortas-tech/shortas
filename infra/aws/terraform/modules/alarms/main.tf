# CloudWatch alarms. Each notifies the topic when it starts and when it is over,
# and links to its entry in docs/deployment/aws-runbook.md.

variable "prefix" {
  type = string
}

variable "topic_arn" {
  type = string
}

variable "alarms" {
  description = <<-TEXT
    By name:
      about       what is wrong, in one sentence
      runbook     heading of its entry in the runbook
      metrics     by ID: namespace, name, dimensions and stat
      expression  combines the metrics. Not needed for a single one.
      above       it is a problem above this number, or
      below       below this one
      minutes     length of a period, 1 by default
      periods     how many periods in a row, 1 by default
      of          or how many of this many
      silence     when nothing is measured: `ok` (default), `problem`, or
                  `unknown`, which notifies nobody. `problem` alone is late:
                  CloudWatch waits until older, good values are out of its
                  sight. So also fill the gaps in the expression.
  TEXT
  type = map(object({
    about      = string
    runbook    = string
    metrics    = map(object({ namespace = string, name = string, dimensions = map(string), stat = string }))
    expression = optional(string)
    above      = optional(number)
    below      = optional(number)
    minutes    = optional(number, 1)
    periods    = optional(number, 1)
    of         = optional(number)
    silence    = optional(string, "ok")
  }))
  validation {
    condition     = alltrue([for alarm in values(var.alarms) : (alarm.above == null) != (alarm.below == null)])
    error_message = "Each alarm needs either `above` or `below`."
  }
  validation {
    condition     = alltrue([for alarm in values(var.alarms) : length(alarm.metrics) == 1 || alarm.expression != null])
    error_message = "Several metrics need an expression."
  }
}

locals {
  runbook = "https://github.com/shortas-tech/shortas/blob/main/docs/deployment/aws-runbook.md"
}

resource "aws_cloudwatch_metric_alarm" "this" {
  for_each            = var.alarms
  alarm_name          = "${var.prefix}-${each.key}"
  alarm_description   = "${each.value.about}\n\nWhat to do: ${local.runbook}#${lower(replace(each.value.runbook, " ", "-"))}"
  comparison_operator = each.value.above != null ? "GreaterThanThreshold" : "LessThanThreshold"
  threshold           = each.value.above != null ? each.value.above : each.value.below
  datapoints_to_alarm = each.value.periods
  evaluation_periods  = coalesce(each.value.of, each.value.periods)
  treat_missing_data  = { ok = "notBreaching", problem = "breaching", unknown = "missing" }[each.value.silence]
  alarm_actions       = [var.topic_arn]
  ok_actions          = [var.topic_arn]

  dynamic "metric_query" {
    for_each = each.value.metrics
    content {
      id          = metric_query.key
      return_data = each.value.expression == null
      metric {
        namespace   = metric_query.value.namespace
        metric_name = metric_query.value.name
        dimensions  = metric_query.value.dimensions
        stat        = metric_query.value.stat
        period      = each.value.minutes * 60
      }
    }
  }

  dynamic "metric_query" {
    for_each = each.value.expression == null ? [] : [each.value.expression]
    content {
      id          = "result"
      expression  = metric_query.value
      label       = each.key
      return_data = true
    }
  }
}

output "arns" {
  value = { for name, alarm in aws_cloudwatch_metric_alarm.this : name => alarm.arn }
}

output "runbook_entries" {
  value = toset([for alarm in values(var.alarms) : alarm.runbook])
}
