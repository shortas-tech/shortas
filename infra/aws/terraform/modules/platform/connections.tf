# Every connection that is allowed, in one place. Security group rules are
# generated from these maps, and nothing else in this module opens a port.
#
# Services and stores are named; the other ends are:
#   *-link            endpoint in the front VPC for something in the backend
#   resource-gateway  where the database, broker and search links arrive
#   internal-nlb      where the internal APIs' link arrives
#   router-nlb, api-alb  the public load balancers
#   front-aws, backend-aws  endpoints of AWS services in that VPC

locals {
  # The seven ports the front can reach in the backend, and who can.
  front_to_backend = {
    "broker"               = { link = "broker-link", port = 5671, from = ["click-router", "api"] }
    "database"             = { link = "database-link", port = 5432, from = ["api"] }
    "search"               = { link = "search-link", port = 443, from = ["api"] }
    "click-router-api"     = { link = "internal-apis-link", port = 5810, from = ["api"] }
    "click-aggregator-api" = { link = "internal-apis-link", port = 5820, from = ["api"] }
    "domain-verifier"      = { link = "internal-apis-link", port = 5830, from = ["api"] }
    "route-verifier"       = { link = "internal-apis-link", port = 5831, from = ["api"] }
  }

  internal_apis = {
    "click-router-api"     = 5810
    "click-aggregator-api" = 5820
    "domain-verifier"      = 5830
    "route-verifier"       = 5831
  }

  # Inside one VPC: "from > to" = port
  inside = {
    # Front
    "router-nlb > click-router:5800" = 5800
    "router-nlb > click-router:4433" = 4433
    "router-nlb > click-router:9092" = 9092 # health checks only: the NLB has no such listener
    "api-alb > api:8080"             = 8080
    "click-router > pages:5801"      = 5801

    # Backend, from the front's links
    "resource-gateway > broker:5671"           = 5671
    "resource-gateway > database:5432"         = 5432
    "resource-gateway > search:443"            = 443
    "internal-nlb > click-router-api:5810"     = 5810
    "internal-nlb > click-aggregator-api:5820" = 5820
    "internal-nlb > domain-verifier:5830"      = 5830
    "internal-nlb > route-verifier:5831"       = 5831

    # Between backend services
    "cert-bot > click-router-api:5810"    = 5810
    "route-verifier > safe-browsing:5000" = 5000

    # Backend services to stores
    "click-router-api > broker:5671"          = 5671
    "click-tracker > broker:5671"             = 5671
    "domain-verifier > broker:5671"           = 5671
    "route-verifier > broker:5671"            = 5671
    "route-icon-worker > broker:5671"         = 5671
    "notification-worker > broker:5671"       = 5671
    "cert-bot > broker:5671"                  = 5671
    "notification-worker > database:5432"     = 5432
    "billing-sync > database:5432"            = 5432
    "click-tracker > cache:6379"              = 6379
    "click-aggregator > clickhouse:8123"      = 8123
    "click-aggregator-api > clickhouse:8123"  = 8123
    "conversion-attributor > clickhouse:8123" = 8123
    "cert-bot > acme-account:2049"            = 2049

    # Preparing the databases during a release
    "db-setup > database:5432"   = 5432
    "db-setup > clickhouse:8123" = 8123
  }

  # To the internet, through NAT.
  to_internet = {
    "api"                 = { tcp = [443] }            # Cognito, Polar
    "cert-bot"            = { tcp = [443] }            # Let's Encrypt
    "billing-sync"        = { tcp = [443] }            # Polar
    "notification-worker" = { tcp = [443] }            # SES
    "safe-browsing"       = { tcp = [443] }            # Google
    "route-icon-worker"   = { tcp = [80, 443] }        # sites' icons
    "domain-verifier"     = { tcp = [53], udp = [53] } # public DNS servers
    "clickhouse"          = { tcp = [80, 443] }        # packages at first start
  }

  # From the internet, to the public load balancers only.
  from_internet = {
    "router-nlb" = [80, 443]
    "api-alb"    = [80, 443]
  }

  front_services = ["click-router", "pages", "api"]
  backend_services = [
    "click-router-api", "click-tracker", "click-aggregator", "click-aggregator-api", "conversion-attributor",
    "cert-bot", "domain-verifier", "route-verifier", "route-icon-worker", "notification-worker", "billing-sync",
    "safe-browsing", "db-setup",
  ]
  services = concat(local.front_services, local.backend_services)

  # Groups that aren't a service's own: name => VPC
  other_groups = {
    "router-nlb"         = "front"
    "api-alb"            = "front"
    "front-aws"          = "front"
    "broker-link"        = "front"
    "database-link"      = "front"
    "search-link"        = "front"
    "internal-apis-link" = "front"
    "backend-aws"        = "backend"
    "resource-gateway"   = "backend"
    "internal-nlb"       = "backend"
    "broker"             = "backend"
    "database"           = "backend"
    "search"             = "backend"
    "cache"              = "backend"
    "clickhouse"         = "backend"
    "acme-account"       = "backend"
  }

  groups = merge(
    { for name, group in aws_security_group.other : name => group.id },
    { for name, identity in module.identity : name => identity.security_group_id },
  )

  # AWS services: everything that runs, to the endpoints of its VPC.
  aws_clients = merge(
    { for name in local.front_services : name => "front" },
    { for name in concat(local.backend_services, ["clickhouse"]) : name => "backend" },
  )

  rules = merge(
    merge([for target, link in local.front_to_backend : {
      for from in link.from : "${from} > ${link.link}:${link.port}" => { from = from, to = link.link, port = link.port }
    }]...),
    { for key, port in local.inside : key => {
      from = split(" > ", key)[0], to = split(":", split(" > ", key)[1])[0], port = port
    } },
    { for name, vpc in local.aws_clients : "${name} > ${vpc}-aws:443" => { from = name, to = "${vpc}-aws", port = 443 } },
  )

  internet_rules = merge([for name, protocols in local.to_internet : merge([for protocol, ports in protocols : {
    for port in ports : "${name} > internet:${port}/${protocol}" => { from = name, port = port, protocol = protocol }
  }]...)]...)

  public_rules = merge([for name, ports in local.from_internet : {
    for port in ports : "internet > ${name}:${port}" => { to = name, port = port }
  }]...)
}

resource "aws_security_group" "other" {
  for_each    = local.other_groups
  name        = "${local.prefix}-${each.key}"
  description = each.key
  vpc_id      = each.value == "front" ? module.front.vpc_id : module.backend.vpc_id
  tags        = { Name = "${local.prefix}-${each.key}" }
}

resource "aws_vpc_security_group_egress_rule" "to_group" {
  for_each                     = local.rules
  security_group_id            = local.groups[each.value.from]
  referenced_security_group_id = local.groups[each.value.to]
  ip_protocol                  = "tcp"
  from_port                    = each.value.port
  to_port                      = each.value.port
  description                  = "to ${each.value.to}"
}

resource "aws_vpc_security_group_ingress_rule" "from_group" {
  for_each                     = local.rules
  security_group_id            = local.groups[each.value.to]
  referenced_security_group_id = local.groups[each.value.from]
  ip_protocol                  = "tcp"
  from_port                    = each.value.port
  to_port                      = each.value.port
  description                  = "from ${each.value.from}"
}

resource "aws_vpc_security_group_egress_rule" "to_internet" {
  for_each          = local.internet_rules
  security_group_id = local.groups[each.value.from]
  cidr_ipv4         = "0.0.0.0/0"
  ip_protocol       = each.value.protocol
  from_port         = each.value.port
  to_port           = each.value.port
  description       = "to the internet"
}

resource "aws_vpc_security_group_ingress_rule" "from_internet" {
  for_each          = local.public_rules
  security_group_id = local.groups[each.value.to]
  cidr_ipv4         = "0.0.0.0/0"
  ip_protocol       = "tcp"
  from_port         = each.value.port
  to_port           = each.value.port
  description       = "from the internet"
}

# S3 and DynamoDB, which are reached through routes instead of an address in
# the VPC. Images are pulled from S3 too.
resource "aws_vpc_security_group_egress_rule" "to_gateway" {
  for_each = merge([for name, vpc in local.aws_clients : {
    for service in ["s3", "dynamodb"] : "${name} > ${service}" => { from = name, vpc = vpc, service = service }
  }]...)
  security_group_id = local.groups[each.value.from]
  prefix_list_id    = (each.value.vpc == "front" ? module.front : module.backend).prefix_list_ids[each.value.service]
  ip_protocol       = "tcp"
  from_port         = 443
  to_port           = 443
  description       = "to ${each.value.service}"
}
