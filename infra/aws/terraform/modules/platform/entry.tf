# What the internet can reach: Click Router, the Management API, and the
# sites and images in sites.tf.

# ── Click Router: a network load balancer with fixed addresses ───────────
# TCP is passed through, so the router presents each domain's certificate
# and sees each visitor's address.

resource "aws_eip" "router" {
  for_each = toset(var.zones)
  domain   = "vpc"
  tags     = { Name = "${local.prefix}-router-${each.key}" }

  # Customers' domains point at these. Losing one breaks their links.
  lifecycle {
    prevent_destroy = true
  }
}

resource "aws_lb" "router" {
  name                             = "${local.prefix}-router"
  load_balancer_type               = "network"
  security_groups                  = [local.groups["router-nlb"]]
  enable_cross_zone_load_balancing = true
  enable_deletion_protection       = var.highly_available

  dynamic "subnet_mapping" {
    for_each = aws_eip.router
    content {
      subnet_id     = module.front.public_subnet_ids[subnet_mapping.key]
      allocation_id = subnet_mapping.value.id
    }
  }
}

resource "aws_lb_target_group" "router" {
  for_each             = { "80" = 5800, "443" = 4433 }
  name                 = "${local.prefix}-router-${each.key}"
  port                 = each.value
  protocol             = "TCP"
  target_type          = "ip"
  vpc_id               = module.front.vpc_id
  preserve_client_ip   = true
  deregistration_delay = 60

  # On 5800 every path is a link, so health is asked on the metrics port.
  health_check {
    protocol = "HTTP"
    port     = "9092"
    path     = "/health"
    interval = 10
  }
}

resource "aws_lb_listener" "router" {
  for_each          = aws_lb_target_group.router
  load_balancer_arn = aws_lb.router.arn
  port              = tonumber(each.key)
  protocol          = "TCP"
  default_action {
    type             = "forward"
    target_group_arn = each.value.arn
  }
}

# ── Management API: an application load balancer with a firewall ─────────

resource "aws_lb" "api" {
  name                       = "${local.prefix}-api"
  load_balancer_type         = "application"
  subnets                    = values(module.front.public_subnet_ids)
  security_groups            = [local.groups["api-alb"]]
  drop_invalid_header_fields = true
  enable_deletion_protection = var.highly_available

  access_logs {
    bucket  = aws_s3_bucket.this["logs"].bucket
    prefix  = "api"
    enabled = true
  }

  depends_on = [aws_s3_bucket_policy.this]
}

resource "aws_lb_target_group" "api" {
  name                 = "${local.prefix}-api"
  port                 = 8080
  protocol             = "HTTP"
  target_type          = "ip"
  vpc_id               = module.front.vpc_id
  deregistration_delay = 30

  # Not /health, which fails while search or storage is down: restarting the
  # API would not help then.
  health_check {
    path     = "/health/live"
    interval = 15
  }
}

resource "aws_lb_listener" "api" {
  load_balancer_arn = aws_lb.api.arn
  port              = 443
  protocol          = "HTTPS"
  ssl_policy        = "ELBSecurityPolicy-TLS13-1-2-2021-06"
  certificate_arn   = aws_acm_certificate_validation.this.certificate_arn
  default_action {
    type = "fixed-response"
    fixed_response {
      content_type = "text/plain"
      status_code  = "404"
    }
  }
}

# Every path of the API's host, including Polar's webhook.
resource "aws_lb_listener_rule" "api" {
  listener_arn = aws_lb_listener.api.arn
  action {
    type             = "forward"
    target_group_arn = aws_lb_target_group.api.arn
  }
  condition {
    host_header {
      values = ["api.${var.domain}"]
    }
  }
}

resource "aws_lb_listener" "api_redirect" {
  load_balancer_arn = aws_lb.api.arn
  port              = 80
  protocol          = "HTTP"
  default_action {
    type = "redirect"
    redirect {
      port        = "443"
      protocol    = "HTTPS"
      status_code = "HTTP_301"
    }
  }
}

resource "aws_wafv2_web_acl" "api" {
  name  = "${local.prefix}-api"
  scope = "REGIONAL"

  default_action {
    allow {}
  }

  # Links contain arbitrary addresses, which these rules can mistake for
  # attacks. So they only count until their matches were reviewed.
  dynamic "rule" {
    for_each = {
      AWSManagedRulesAmazonIpReputationList = 1
      AWSManagedRulesKnownBadInputsRuleSet  = 2
      AWSManagedRulesCommonRuleSet          = 3
    }
    content {
      name     = rule.key
      priority = rule.value
      override_action {
        dynamic "count" {
          for_each = var.waf_blocks ? [] : [1]
          content {}
        }
        dynamic "none" {
          for_each = var.waf_blocks ? [1] : []
          content {}
        }
      }
      statement {
        managed_rule_group_statement {
          vendor_name = "AWS"
          name        = rule.key
        }
      }
      visibility_config {
        cloudwatch_metrics_enabled = true
        sampled_requests_enabled   = true
        metric_name                = rule.key
      }
    }
  }

  rule {
    name     = "RateLimit"
    priority = 10
    action {
      block {}
    }
    statement {
      rate_based_statement {
        aggregate_key_type    = "IP"
        evaluation_window_sec = 300
        limit                 = 3000
      }
    }
    visibility_config {
      cloudwatch_metrics_enabled = true
      sampled_requests_enabled   = true
      metric_name                = "RateLimit"
    }
  }

  visibility_config {
    cloudwatch_metrics_enabled = true
    sampled_requests_enabled   = true
    metric_name                = "${local.prefix}-api"
  }
}

resource "aws_wafv2_web_acl_association" "api" {
  resource_arn = aws_lb.api.arn
  web_acl_arn  = aws_wafv2_web_acl.api.arn
}
