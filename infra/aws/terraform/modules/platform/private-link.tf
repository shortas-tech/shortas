# How the front reaches the backend. Connections can only be opened from the
# front, and only to what is published here.

# ── Internal APIs: one load balancer behind an endpoint service ──────────

resource "aws_lb" "internal_apis" {
  name                             = "${local.prefix}-internal"
  internal                         = true
  load_balancer_type               = "network"
  subnets                          = module.backend.isolated_subnet_ids
  security_groups                  = [local.groups["internal-nlb"]]
  enable_cross_zone_load_balancing = true

  # The group has no inbound rules, so nothing in the backend can connect.
  # Traffic from the front was checked at the link, by the caller's group.
  enforce_security_group_inbound_rules_on_private_link_traffic = "off"
}

resource "aws_lb_target_group" "internal_api" {
  for_each           = local.internal_apis
  name               = "${local.prefix}-${each.value}"
  port               = each.value
  protocol           = "TCP"
  target_type        = "ip"
  vpc_id             = module.backend.vpc_id
  preserve_client_ip = false # targets accept the load balancer's group

  deregistration_delay = 30
  health_check {
    protocol = "HTTP"
    path     = "/public/health"
    interval = 10
  }
}

resource "aws_lb_listener" "internal_api" {
  for_each          = local.internal_apis
  load_balancer_arn = aws_lb.internal_apis.arn
  port              = each.value
  protocol          = "TCP"
  default_action {
    type             = "forward"
    target_group_arn = aws_lb_target_group.internal_api[each.key].arn
  }
}

resource "aws_vpc_endpoint_service" "internal_apis" {
  acceptance_required        = false
  allowed_principals         = ["arn:aws:iam::${local.account}:root"]
  network_load_balancer_arns = [aws_lb.internal_apis.arn]
  tags                       = { Name = "${local.prefix}-internal-apis" }
}

resource "aws_vpc_endpoint" "internal_apis" {
  vpc_id             = module.front.vpc_id
  service_name       = aws_vpc_endpoint_service.internal_apis.service_name
  vpc_endpoint_type  = "Interface"
  subnet_ids         = module.front.endpoint_subnet_ids
  security_group_ids = [local.groups["internal-apis-link"]]
  tags               = { Name = "${local.prefix}-internal-apis" }
}

resource "aws_route53_zone" "internal_apis" {
  name = "apis.internal"
  vpc {
    vpc_id = module.front.vpc_id
  }
}

resource "aws_route53_record" "internal_apis" {
  zone_id = aws_route53_zone.internal_apis.zone_id
  name    = "backend.apis.internal"
  type    = "A"
  alias {
    name                   = aws_vpc_endpoint.internal_apis.dns_entry[0].dns_name
    zone_id                = aws_vpc_endpoint.internal_apis.dns_entry[0].hosted_zone_id
    evaluate_target_health = false
  }
}

# ── Database, broker and search: resource endpoints ──────────────────────
# Clients keep using each store's own name, or its certificate would not
# match, so the front resolves exactly that name to the link.

locals {
  linked_stores = {
    database = { host = aws_rds_cluster.this.endpoint, port = 5432, arn = aws_rds_cluster.this.arn }
    broker   = { host = local.broker_host, port = 5671, arn = null }
    search   = { host = aws_opensearch_domain.this.endpoint, port = 443, arn = null }
  }
}

resource "aws_vpclattice_resource_gateway" "stores" {
  name               = "${local.prefix}-stores"
  vpc_id             = module.backend.vpc_id
  subnet_ids         = module.backend.isolated_subnet_ids
  security_group_ids = [local.groups["resource-gateway"]]
}

resource "aws_vpclattice_resource_configuration" "store" {
  for_each                    = { database = "ARN", broker = "SINGLE", search = "SINGLE" }
  name                        = "${local.prefix}-${each.key}"
  type                        = each.value
  resource_gateway_identifier = aws_vpclattice_resource_gateway.stores.id
  protocol                    = each.value == "ARN" ? null : "TCP"
  port_ranges                 = each.value == "ARN" ? null : [tostring(local.linked_stores[each.key].port)]

  # The front may use it, but it can't be passed on to other networks.
  allow_association_to_shareable_service_network = false

  resource_configuration_definition {
    dynamic "arn_resource" {
      for_each = each.value == "ARN" ? [1] : []
      content {
        arn = local.linked_stores[each.key].arn
      }
    }
    dynamic "dns_resource" {
      for_each = each.value == "ARN" ? [] : [1]
      content {
        domain_name     = local.linked_stores[each.key].host
        ip_address_type = "IPV4"
      }
    }
  }

  depends_on = [aws_rds_cluster_instance.this]
}

resource "aws_vpc_endpoint" "store" {
  for_each                   = aws_vpclattice_resource_configuration.store
  vpc_id                     = module.front.vpc_id
  vpc_endpoint_type          = "Resource"
  resource_configuration_arn = each.value.arn
  subnet_ids                 = module.front.endpoint_subnet_ids
  security_group_ids         = [local.groups["${each.key}-link"]]
  tags                       = { Name = "${local.prefix}-${each.key}" }
}

data "aws_vpc_endpoint_associations" "store" {
  for_each        = aws_vpc_endpoint.store
  vpc_endpoint_id = each.value.id
}

resource "aws_route53_zone" "store" {
  for_each = { database = 1, broker = 1, search = 1 }
  name     = local.linked_stores[each.key].host
  vpc {
    vpc_id = module.front.vpc_id
  }
}

resource "aws_route53_record" "store" {
  for_each = { database = 1, broker = 1, search = 1 }
  zone_id  = aws_route53_zone.store[each.key].zone_id
  name     = local.linked_stores[each.key].host
  type     = "A"
  alias {
    name                   = data.aws_vpc_endpoint_associations.store[each.key].associations[0].dns_entry[0].dns_name
    zone_id                = data.aws_vpc_endpoint_associations.store[each.key].associations[0].dns_entry[0].hosted_zone_id
    evaluate_target_health = false
  }
}
