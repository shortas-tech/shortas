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
    defaults = { repository_url = "123456789012.dkr.ecr.us-east-1.amazonaws.com/x", arn = "arn:aws:ecr:us-east-1:123456789012:repository/shortas/test/notification-worker" }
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
    defaults = { arn = "arn:aws:iam::123456789012:role/shortas-test-conversion-attributor-start" }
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
    defaults = { id = "ns-1", arn = "arn:aws:servicediscovery:us-east-1:123456789012:namespace/ns-1" }
  }
  mock_resource "aws_service_discovery_service" {
    defaults = { arn = "arn:aws:servicediscovery:us-east-1:123456789012:service/s" }
  }
}

mock_provider "random" {
  override_during = plan
  mock_resource "random_password" {
    defaults = { result = "generated-password" }
  }
}

variables {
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
  sizes = {
    database_min_capacity = 0.5, database_max_capacity = 1, cache_node = "cache.t4g.micro", broker_instance = "mq.m7g.medium"
    search_instance       = "t3.small.search", search_volume_gb = 10, clickhouse_instance = "r7i.large", clickhouse_volume_gb = 50
  }
}

run "connections" {
  command = plan

  assert {
    condition = { for target, link in local.front_to_backend : target => link.port } == {
      "broker"               = 5671, "database" = 5432, "search" = 443, "click-router-api" = 5810
      "click-aggregator-api" = 5820, "domain-verifier" = 5830, "route-verifier" = 5831
    }
    error_message = "The front must reach exactly seven ports of the backend."
  }

  assert {
    condition     = [for target, link in local.front_to_backend : target if contains(link.from, "click-router")] == ["broker"]
    error_message = "Click Router must reach only the broker."
  }

  assert {
    condition     = length([for target, link in local.front_to_backend : target if length(setsubtract(link.from, ["click-router", "api"])) > 0]) == 0
    error_message = "Only Click Router and the API may reach the backend."
  }

  # Everything between the networks goes through a link: no rule names groups
  # of both.
  assert {
    condition = alltrue([for rule in values(local.rules) :
      contains(concat(local.front_services, [for name, vpc in local.other_groups : name if vpc == "front"]), rule.from) ==
      contains(concat(local.front_services, [for name, vpc in local.other_groups : name if vpc == "front"]), rule.to)
    ])
    error_message = "A rule connects the two networks directly."
  }

  # What arrives at the backend's side of the links is what the front may reach.
  assert {
    condition = toset([for rule in values(local.rules) : "${rule.to}:${rule.port}" if contains(["resource-gateway", "internal-nlb"], rule.from)]) == (
      toset([for target, link in local.front_to_backend : "${target}:${link.port}"])
    )
    error_message = "The links and the backend's rules differ."
  }

  assert {
    condition     = toset(keys(local.public_rules)) == toset(["internet > router-nlb:80", "internet > router-nlb:443", "internet > api-alb:80", "internet > api-alb:443"])
    error_message = "Only the two public load balancers may be open, on 80 and 443."
  }

  assert {
    condition     = alltrue([for rule in values(local.public_rules) : lookup(local.other_groups, rule.to, "backend") == "front"])
    error_message = "Something in the backend accepts connections from the internet."
  }

  assert {
    condition = alltrue(concat(
      [for rule in aws_vpc_security_group_ingress_rule.from_group : rule.cidr_ipv4 == null],
      [for rule in aws_vpc_security_group_egress_rule.to_group : rule.cidr_ipv4 == null],
      [for rule in aws_vpc_security_group_egress_rule.to_internet : rule.cidr_ipv4 == "0.0.0.0/0"],
    ))
    error_message = "A rule allows a range of the networks' addresses."
  }

  assert {
    condition     = !anytrue([for rule in values(local.internet_rules) : contains(["click-router", "pages"], rule.from)])
    error_message = "Click Router and pages need no internet access."
  }
}

run "nothing_in_the_backend_is_public" {
  command = plan

  assert {
    condition     = keys(module.backend.public_uses) == ["nat_gateways"] && module.backend.public_uses.nat_gateways == ["us-east-1a"]
    error_message = "The backend's public subnets are for one NAT gateway only."
  }

  assert {
    condition = (
      alltrue([for instance in aws_rds_cluster_instance.this : !instance.publicly_accessible]) &&
      !aws_mq_broker.this.publicly_accessible && aws_lb.internal_apis.internal &&
      length(aws_opensearch_domain.this.vpc_options) == 1
    )
    error_message = "A store or load balancer of the backend is public."
  }

  assert {
    condition = alltrue(concat(
      [aws_rds_cluster.this.storage_encrypted, aws_efs_file_system.acme_account.encrypted],
      [aws_elasticache_replication_group.this.at_rest_encryption_enabled == "true", aws_elasticache_replication_group.this.transit_encryption_enabled],
      [aws_opensearch_domain.this.encrypt_at_rest[0].enabled, aws_opensearch_domain.this.domain_endpoint_options[0].enforce_https],
      [for stream in aws_kinesis_stream.this : stream.encryption_type == "KMS"],
      [for table in aws_dynamodb_table.this : table.server_side_encryption[0].enabled],
    ))
    error_message = "A store isn't encrypted."
  }

  assert {
    condition = alltrue([for block in aws_s3_bucket_public_access_block.this :
      block.block_public_acls && block.block_public_policy && block.ignore_public_acls && block.restrict_public_buckets
    ]) && keys(aws_s3_bucket_public_access_block.this) == keys(local.buckets)
    error_message = "A bucket allows public access."
  }
}

run "access" {
  command = plan

  assert {
    condition = alltrue([for action in flatten([for statement in local.policies["click-router"] : statement.Action]) :
      contains(["dynamodb:GetItem", "dynamodb:Query", "kinesis:PutRecords", "logs:CreateLogStream", "logs:PutLogEvents"], action)
    ])
    error_message = "Click Router may only read tables, send events and write its metrics."
  }

  assert {
    condition     = !anytrue(flatten([for name, statements in local.policies : [for statement in statements : contains(statement.Resource, "*") || anytrue([for action in statement.Action : endswith(action, ":*")])]]))
    error_message = "A role may do anything, or anywhere."
  }

  assert {
    condition     = [for name, names in local.secret_names : name if contains(names, "APP__DATABASE__PASSWORD")] == ["api", "billing-sync", "notification-worker"] && toset(keys(local.database_users)) == toset(["api", "billing-sync", "notification-worker"])
    error_message = "Only services with a database user may have its password."
  }

  assert {
    condition     = toset(keys(module.identity)) == toset(concat(local.front_services, local.backend_services)) && length(module.identity) == 16
    error_message = "Every service needs its own identity."
  }

  assert {
    condition = length(keys(aws_dynamodb_table.this)) == 8 && !contains(keys(aws_dynamodb_table.this), "challenges") && (
      aws_dynamodb_table.this["stream-positions"].hash_key == "reader" && aws_dynamodb_table.this["stream-positions"].range_key == "item"
    ) && alltrue([for stream in aws_kinesis_stream.this : stream.retention_period == 168])
    error_message = "Tables or streams differ from what the services use."
  }

  assert {
    condition     = alltrue([for rule in aws_wafv2_web_acl.api.rule : length(rule.override_action) == 0 || try(length(rule.override_action[0].count) == 1, false)])
    error_message = "Managed firewall rules must only count at first."
  }

  assert {
    condition     = alltrue([for group in aws_lb_target_group.router : group.preserve_client_ip == "true" && group.health_check[0].port == "9092" && group.health_check[0].path == "/health"])
    error_message = "Click Router needs visitors' addresses, and its health is on the metrics port."
  }
}

run "releases" {
  command = plan
  variables {
    github_subject = "repo:owner@1/name@2"
  }

  assert {
    condition = { for role, resource in aws_iam_role.github : role => jsondecode(resource.assume_role_policy).Statement[0].Condition.StringEquals } == {
      plan    = { "token.actions.githubusercontent.com:aud" = "sts.amazonaws.com", "token.actions.githubusercontent.com:sub" = "repo:owner@1/name@2:environment:test-plan" }
      release = { "token.actions.githubusercontent.com:aud" = "sts.amazonaws.com", "token.actions.githubusercontent.com:sub" = "repo:owner@1/name@2:environment:test" }
    }
    error_message = "A role must be limited to one repository and one GitHub environment."
  }

  assert {
    condition = alltrue([for action in flatten([for statement in jsondecode(local.github_policies["plan"]).Statement : statement.Action]) :
      can(regex(":(Get|Describe|List)", action))
    ])
    error_message = "Planning may only look."
  }

  # The platform's state has every password.
  assert {
    condition = alltrue([for policy in values(local.github_policies) :
      !strcontains(policy, "platform.tfstate") && !strcontains(policy, "secretsmanager") && !strcontains(policy, "arn:aws:s3:::${local.state_bucket}/*")
    ])
    error_message = "GitHub must not read the platform's state or secrets."
  }

  # Everything a release may change. None of it creates, changes or deletes a
  # store, network, load balancer, key or user.
  assert {
    condition = toset([for action in flatten([for statement in jsondecode(local.github_policies["release"]).Statement : statement.Action if statement.Effect == "Allow"]) :
      split(":", action)[0] if !can(regex(":(Get|Describe|List|Filter|Batch)", action))
      ]) == toset(["application-autoscaling", "cloudfront", "cloudwatch", "ecr", "ecs", "iam", "s3", "servicediscovery"]) && (
      toset([for action in flatten([for statement in jsondecode(local.github_policies["release"]).Statement : statement.Action]) : action if startswith(action, "iam:")]) == toset(["iam:PassRole", "iam:CreateServiceLinkedRole"])
    )
    error_message = "A release may change more than services, images and files."
  }

  assert {
    condition     = alltrue([for policy in values(local.github_policies) : length(policy) < 10240])
    error_message = "AWS accepts at most 10,240 characters."
  }

  assert {
    condition     = strcontains(aws_iam_role_policy.db_setup_administrator.policy, "secret:admin") && !anytrue([for name, statements in local.policies : strcontains(jsonencode(statements), "secret")])
    error_message = "Only the database setup may read the administrator's password."
  }

  assert {
    condition     = random_password.clickhouse.result == "generated-password" && !strcontains(aws_s3_object.for_releases.content, "generated-password")
    error_message = "What releases read must not contain passwords."
  }
}

run "no_releases_from_github" {
  command = plan
  assert {
    condition     = length(aws_iam_role.github) == 0
    error_message = "Without a repository there must be no roles for it."
  }
}

# Linking the database by ARN would send writes to a replica.
run "stores_are_linked_by_name" {
  command = plan
  assert {
    condition = alltrue([for name, store in aws_vpclattice_resource_configuration.store :
      store.type == "SINGLE" && store.resource_configuration_definition[0].dns_resource[0].domain_name == local.linked_stores[name].host
    ]) && local.linked_stores.database.host == aws_rds_cluster.this.endpoint
    error_message = "Each store must be linked by the one name its clients use."
  }
}

run "highly_available" {
  command = plan
  variables {
    highly_available = true
    zones            = ["us-east-1a", "us-east-1b", "us-east-1c"]
  }
  assert {
    condition     = length(module.backend.public_uses.nat_gateways) == 3 && length(aws_rds_cluster_instance.this) == 2 && aws_rds_cluster.this.deletion_protection && length(aws_eip.router) == 3
    error_message = "Replicas, NAT gateways or protection are missing."
  }
}

run "sign_in_has_its_own_address" {
  command = plan
  assert {
    condition     = local.cognito_login == "https://auth.example.com" && length(aws_route53_record.sign_in) == 1
    error_message = "People must sign in at the environment's own domain."
  }
  assert {
    condition     = toset(keys(aws_cognito_managed_login_branding.app)) == toset(keys(aws_cognito_user_pool_client.app))
    error_message = "An app without a style has no sign-in page."
  }
}

# Cognito refuses its own address while the domain has no public record.
run "sign_in_before_going_live" {
  command = plan
  variables {
    publish_dns = false
  }
  assert {
    condition     = local.cognito_login == "https://shortas-test-123456789012.auth.us-east-1.amazoncognito.com" && length(aws_cognito_user_pool_domain.own) == 0
    error_message = "Before the domain is public, sign-in must use Cognito's address."
  }
}

# Terraform's ARN and name formats aside, a script must never contain a secret.
run "clickhouse_start_script_has_no_password" {
  command = plan
  assert {
    condition     = strcontains(file("${path.module}/../clickhouse-server/start.sh"), "secretsmanager get-secret-value") && !strcontains(file("${path.module}/../clickhouse-server/main.tf"), "random_password")
    error_message = "The password must be read when the instance starts."
  }

  assert {
    condition     = toset([for name, table in aws_dynamodb_table.this : name if !table.point_in_time_recovery[0].enabled]) == toset(["stream-positions"])
    error_message = "Every other table must be backed up."
  }
}

# Counting a log line that Cert Bot no longer writes would never alarm.
run "alarms" {
  command = plan
  variables {
    test_link = "https://links.example.com/check"
  }

  assert {
    condition     = alltrue([for entry in module.alarms.runbook_entries : strcontains(file("../../../../../docs/operate/aws-runbook.md"), "\n## ${entry}\n")])
    error_message = "An alarm has no entry in docs/operate/aws-runbook.md."
  }

  assert {
    condition = alltrue([for filter in aws_cloudwatch_log_metric_filter.certificates : strcontains(
      join("", [for file in ["certificate_worker", "renewal_worker"] : file("../../../../../workers/cert-bot/src/worker/${file}.rs")]), filter.pattern
    )])
    error_message = "Cert Bot doesn't write a line that is counted."
  }

  assert {
    condition     = toset([for name in keys(local.alarms) : name if startswith(name, "address-")]) == toset(["address-api", "address-dashboard", "address-link", "address-router-us-east-1a", "address-router-us-east-1b"])
    error_message = "Every public address must be checked."
  }

  assert {
    condition     = aws_route53_health_check.url["link"].fqdn == "links.example.com" && aws_route53_health_check.url["link"].resource_path == "/check"
    error_message = "The test link is taken apart wrongly."
  }

  assert {
    condition     = !anytrue([for name in keys(local.alarms) : startswith(name, "services-")])
    error_message = "Releases may change alarms with this name."
  }

  assert {
    condition     = length(aws_cloudwatch_dashboard.this.dashboard_body) > 1000
    error_message = "The dashboard is empty."
  }

  assert {
    condition     = alltrue([for alarm in values(local.alarms) : strcontains(try(alarm.expression, ""), "FILL(") if try(alarm.silence, "ok") == "problem"])
    error_message = "An alarm for silence would be late: fill the gaps."
  }
}

run "no_alarms_for_names_that_are_not_public" {
  command = plan
  variables {
    publish_dns = false
  }
  assert {
    condition     = length(aws_route53_health_check.url) == 0 && length(aws_route53_health_check.router) == 2
    error_message = "Only Click Router's addresses exist before going live."
  }
}

run "guide" {
  command = plan

  assert {
    condition     = local.names["docs.${var.domain}"] == module.site["docs"].address && contains(aws_acm_certificate.this.subject_alternative_names, "docs.${var.domain}")
    error_message = "The guide needs its name and a certificate for it."
  }

  assert {
    condition     = { for name, site in local.sites : name => lookup(site, "kind", "app") } == { dashboard = "app", admin = "app", landing = "pages", docs = "pages" }
    error_message = "The landing site and the guide are sites of pages."
  }

  assert {
    condition     = local.sites.landing.env.REACT_APP_DOCS_URL == "https://docs.${var.domain}"
    error_message = "The landing page must link to the guide of its own environment."
  }
}

run "policies_are_off_by_default" {
  command = plan

  assert {
    condition     = local.sites.dashboard.env.REACT_APP_LANDING_URL == "" && local.sites.docs.env.REACT_APP_LANDING_URL == "" && local.sites.landing.env.REACT_APP_GA_MEASUREMENT_ID == "" && output.platform.terms_version == ""
    error_message = "Nothing may link to policies, or ask for them, before they are published."
  }
}

run "policies" {
  command = plan
  variables {
    policies_published = true
    terms_version      = "2027-01-15"
  }

  assert {
    condition     = alltrue([for site in ["dashboard", "docs"] : local.sites[site].env.REACT_APP_LANDING_URL == "https://${var.domain}"]) && output.platform.terms_version == "2027-01-15"
    error_message = "The dashboard and the guide link to the policies, and the services know the version."
  }
}

run "analytics" {
  command = plan
  variables {
    policies_published = true
    ga_measurement_id  = "G-TEST000000"
  }

  assert {
    condition     = [for name, site in local.sites : name if contains(keys(site.env), "REACT_APP_GA_MEASUREMENT_ID")] == ["landing"] && local.sites.landing.env.REACT_APP_GA_MEASUREMENT_ID == "G-TEST000000"
    error_message = "Only the landing site gets the measurement ID."
  }
}

run "analytics_needs_published_policies" {
  command = plan
  variables {
    ga_measurement_id = "G-TEST000000"
  }
  expect_failures = [var.ga_measurement_id]
}

run "terms_need_published_policies" {
  command = plan
  variables {
    terms_version = "2027-01-15"
  }
  expect_failures = [var.terms_version]
}

run "images" {
  command = plan

  assert {
    condition     = data.aws_cloudfront_response_headers_policy.images.name == "Managed-CORS-and-SecurityHeadersPolicy"
    error_message = "The dashboard must be allowed to read a saved QR logo."
  }

  assert {
    condition = toset(flatten([
      for key in aws_cloudfront_cache_policy.images.parameters_in_cache_key_and_forwarded_to_origin : [
        for query in key.query_strings_config : [for names in query.query_strings : names.items]
      ]
    ])) == toset(["t", "v"])
    error_message = "A replaced icon or logo must not be served from the cache."
  }
}
