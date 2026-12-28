# AWS is mocked, so these tests need no account and create nothing.
mock_provider "aws" {
  override_during = plan
  mock_data "aws_region" {
    defaults = { region = "us-east-1" }
  }
  mock_data "aws_caller_identity" {
    defaults = { account_id = "123456789012" }
  }
  mock_data "aws_vpc_endpoint_associations" {
    defaults = { associations = [{
      associated_resource_accessibility = "", associated_resource_arn = "", id = "", resource_configuration_group_arn = ""
      service_network_arn               = "", service_network_name = "", tags = {}, private_dns_entry = []
      dns_entry                         = [{ dns_name = "store.example", hosted_zone_id = "Z1" }]
    }] }
  }
  mock_resource "aws_sns_topic" {
    defaults = { arn = "arn:aws:sns:us-east-1:123456789012:alarms" }
  }
  mock_resource "aws_route53_health_check" {
    defaults = { id = "check-1" }
  }
  mock_resource "aws_cloudwatch_log_group" {
    defaults = { arn = "arn:aws:logs:us-east-1:123456789012:log-group:x" }
  }
  mock_resource "aws_cloudwatch_metric_alarm" {
    defaults = { arn = "arn:aws:cloudwatch:us-east-1:123456789012:alarm:x" }
  }
  mock_resource "aws_security_group" {
    defaults = { id = "sg-1" }
  }
  mock_resource "aws_vpc" {
    defaults = { id = "vpc-1" }
  }
  mock_resource "aws_subnet" {
    defaults = { id = "subnet-1" }
  }
  mock_resource "aws_secretsmanager_secret" {
    defaults = { arn = "arn:aws:secretsmanager:us-east-1:123456789012:secret:x" }
  }
  mock_resource "aws_ecr_repository" {
    defaults = { repository_url = "123456789012.dkr.ecr.us-east-1.amazonaws.com/x" }
  }
  mock_resource "aws_efs_file_system" {
    defaults = { id = "fs-1", arn = "arn:aws:elasticfilesystem:us-east-1:123456789012:file-system/fs-1" }
  }
  mock_resource "aws_efs_access_point" {
    defaults = { id = "fsap-1", arn = "arn:aws:elasticfilesystem:us-east-1:123456789012:access-point/fsap-1" }
  }
  mock_resource "aws_instance" {
    defaults = { id = "i-1", private_ip = "10.2.1.1" }
  }
  mock_resource "aws_cognito_user_pool" {
    defaults = { id = "us-east-1_abc" }
  }
  mock_resource "aws_cognito_user_pool_client" {
    defaults = { id = "client" }
  }
  mock_resource "aws_eip" {
    defaults = { public_ip = "192.0.2.1" }
  }
  mock_resource "aws_dynamodb_table" {
    defaults = { arn = "arn:aws:dynamodb:us-east-1:123456789012:table/x" }
  }
  mock_resource "aws_kinesis_stream" {
    defaults = { arn = "arn:aws:kinesis:us-east-1:123456789012:stream/x" }
  }
  mock_resource "aws_s3_bucket" {
    defaults = { arn = "arn:aws:s3:::x" }
  }
  mock_resource "aws_route53_zone" {
    defaults = { zone_id = "Z3" }
  }
  mock_resource "aws_vpc_endpoint" {
    defaults = { dns_entry = [{ dns_name = "apis.example", hosted_zone_id = "Z1" }] }
  }
  mock_resource "aws_mq_broker" {
    defaults = { instances = [{ console_url = "", ip_address = "", endpoints = ["amqps://b-1.mq.us-east-1.on.aws:5671"] }] }
  }
  mock_resource "aws_rds_cluster" {
    defaults = {
      arn                = "arn:aws:rds:us-east-1:123456789012:cluster:db"
      endpoint           = "db.cluster-1.us-east-1.rds.amazonaws.com"
      master_user_secret = [{ kms_key_id = "", secret_arn = "arn:aws:secretsmanager:us-east-1:123456789012:secret:admin", secret_status = "active" }]
    }
  }
  mock_resource "aws_opensearch_domain" {
    defaults = { endpoint = "vpc-search.us-east-1.es.amazonaws.com" }
  }
  mock_resource "aws_acm_certificate" {
    defaults = {
      arn                       = "arn:aws:acm:us-east-1:123456789012:certificate/1"
      domain_validation_options = [for name in ["", "www.", "app.", "admin.", "api.", "images.", "auth.", "docs."] : { domain_name = "${name}example.com", resource_record_name = "_${name}example.com", resource_record_type = "CNAME", resource_record_value = "_x" }]
    }
  }
  mock_resource "aws_acm_certificate_validation" {
    defaults = { certificate_arn = "arn:aws:acm:us-east-1:123456789012:certificate/1" }
  }
  mock_resource "aws_sesv2_email_identity" {
    defaults = { dkim_signing_attributes = { tokens = ["a", "b", "c"] } }
  }
  mock_resource "aws_iam_role" {
    defaults = { arn = "arn:aws:iam::123456789012:role/mock" }
  }
  mock_resource "aws_lb" {
    defaults = { arn = "arn:aws:elasticloadbalancing:us-east-1:123456789012:loadbalancer/net/x/1" }
  }
  mock_resource "aws_lb_target_group" {
    defaults = { arn = "arn:aws:elasticloadbalancing:us-east-1:123456789012:targetgroup/x/1" }
  }
  mock_resource "aws_lb_listener" {
    defaults = { arn = "arn:aws:elasticloadbalancing:us-east-1:123456789012:listener/app/x/1/1" }
  }
  mock_resource "aws_wafv2_web_acl" {
    defaults = { arn = "arn:aws:wafv2:us-east-1:123456789012:regional/webacl/x/1" }
  }
  mock_resource "aws_cloudfront_distribution" {
    defaults = { arn = "arn:aws:cloudfront::123456789012:distribution/1", domain_name = "d.cloudfront.net", hosted_zone_id = "Z2" }
  }
  mock_resource "aws_cloudfront_function" {
    defaults = { arn = "arn:aws:cloudfront::123456789012:function/f" }
  }
  mock_resource "aws_vpclattice_resource_configuration" {
    defaults = { arn = "arn:aws:vpc-lattice:us-east-1:123456789012:resourceconfiguration/rcfg-1" }
  }
  mock_resource "aws_ecs_cluster" {
    defaults = { arn = "arn:aws:ecs:us-east-1:123456789012:cluster/c" }
  }
  mock_resource "aws_ecs_task_definition" {
    defaults = { arn = "arn:aws:ecs:us-east-1:123456789012:task-definition/t:1" }
  }
  mock_resource "aws_service_discovery_private_dns_namespace" {
    defaults = { id = "ns-1" }
  }
  mock_resource "aws_service_discovery_service" {
    defaults = { arn = "arn:aws:servicediscovery:us-east-1:123456789012:service/s" }
  }
}

mock_provider "random" {
  override_during = plan
}

variables {
  image_tag         = "abc"
  safe_browsing_tag = "1"
  metrics_agent_tag = "1"
  acme_directory    = "https://acme.example/directory"
  acme_email        = "admin@example.com"
  platform          = {}

  # Of modules/platform
  environment        = "test"
  domain             = "example.com"
  zone_id            = "Z0"
  shared_domains     = ["links.example.com"]
  email_from         = "no-reply@example.com"
  publish_dns        = true
  zones              = ["us-east-1a", "us-east-1b"]
  front_cidr         = "10.1.0.0/16"
  backend_cidr       = "10.2.0.0/16"
  highly_available   = false
  log_retention_days = 1
}

run "platform" {
  command = plan
  module {
    source = "../platform"
  }
  variables {
    billing_enabled = true
    sizes = {
      database_min_capacity = 0.5, database_max_capacity = 1, cache_node = "cache.t4g.micro", broker_instance = "mq.m7g.medium"
      search_instance       = "t3.small.search", search_volume_gb = 10, clickhouse_instance = "r7i.large", clickhouse_volume_gb = 50
    }
  }
}

run "documented" {
  command = plan
  module {
    source = "./tests/documented"
  }
}

run "services" {
  command = plan
  variables {
    platform = run.platform.platform
  }

  # docs/operate/aws-settings.md lists what each service refuses to start
  # without.
  assert {
    condition = alltrue([for name, required in run.documented.required :
      length(setsubtract(required, module.service[name].variables)) == 0
    ]) && length(run.documented.required) == 13
    error_message = "Missing: ${jsonencode({ for name, required in run.documented.required : name => setsubtract(required, try(module.service[name].variables, [])) })}"
  }

  assert {
    condition     = toset(keys(module.service)) == toset(concat(keys(run.documented.required), ["pages", "safe-browsing"]))
    error_message = "A service is missing, or not documented."
  }

  assert {
    condition = !anytrue(flatten([for name, settings in local.settings : [for variable in keys(settings) :
      can(regex("PASSWORD|TXT_SECRET|ACCESS_TOKEN|WEBHOOK_SECRET|RABBITMQ|REDIS|API_KEY", variable))
    ]]))
    error_message = "A secret is in the plain settings."
  }

  # Their images start in another mode unless told otherwise.
  assert {
    condition = alltrue([for name, service in local.services :
      contains(["api", "notification-worker", "billing-sync", "pages", "safe-browsing"], name) || try(service.run, false) || try(service.command, []) == ["-r", "aws"]
    ])
    error_message = "A service would start with `-r production`."
  }

  assert {
    condition     = toset([for name, service in local.services : name if try(service.single, false)]) == toset(["click-tracker", "click-aggregator", "conversion-attributor", "cert-bot", "billing-sync"])
    error_message = "These run one task at a time."
  }

  assert {
    condition     = !contains(keys(local.settings["click-router"]), "APP__NETWORK__TRUSTED_PROXIES")
    error_message = "Click Router must not trust any proxy."
  }
}

run "terms" {
  command = plan
  variables {
    platform = merge(run.platform.platform, { terms_version = "2027-01-15" })
  }
  assert {
    condition     = local.settings["api"].APP__TERMS__VERSION == "2027-01-15"
    error_message = "The API asks for the version set in the platform."
  }
}

run "without_billing" {
  command = plan
  variables {
    platform = merge(run.platform.platform, { billing_enabled = false })
  }
  assert {
    condition     = !contains(keys(module.service), "billing-sync")
    error_message = "Billing Sync would exit at once and be restarted forever."
  }
}

run "monitoring" {
  command = plan
  variables {
    platform = run.platform.platform
  }

  assert {
    condition     = alltrue([for entry in module.alarms.runbook_entries : strcontains(file("../../../../../docs/operate/aws-runbook.md"), "\n## ${entry}\n")])
    error_message = "An alarm has no entry in docs/operate/aws-runbook.md."
  }

  assert {
    condition     = length([for name in keys(local.alarms) : name if endswith(name, "-tasks")]) == length(module.service)
    error_message = "A service that can't keep running must be noticed."
  }

  assert {
    condition     = alltrue([for name, metrics in local.metrics : contains(local.services[name].ports, metrics.port)])
    error_message = "Metrics are read from a port the service doesn't have."
  }

  # An alarm on a metric that isn't sent stays silent.
  assert {
    condition = alltrue(flatten([for alarm in values(local.alarms) : [for metric in values(alarm.metrics) :
      contains(local.metrics[metric.dimensions.Service].names, metric.name) if metric.namespace == local.p.metrics_namespace
    ]]))
    error_message = "An alarm uses a metric that isn't sent."
  }

  assert {
    condition     = alltrue([for alarm in values(local.alarms) : strcontains(try(alarm.expression, ""), "FILL(") if try(alarm.silence, "ok") == "problem"])
    error_message = "An alarm for silence would be late: fill the gaps."
  }
}
