# The dashboard, admin panel, landing page, guide and route images on CloudFront,
# the certificate, and the domain's names.

locals {
  app_env = {
    REACT_APP_AUTH_PROVIDER       = "cognito"
    REACT_APP_AUTH_AUTHORITY      = local.cognito_issuer
    REACT_APP_AUTH_COGNITO_DOMAIN = local.cognito_login
    REACT_APP_PROXY_API_URL       = "https://api.${var.domain}"
  }

  # Headers match each site's nginx.conf.
  sites = {
    dashboard = {
      hosts   = ["app.${var.domain}"]
      frame   = "SAMEORIGIN"
      headers = { "X-XSS-Protection" = "1; mode=block" }
      noindex = false
      env = merge(local.app_env, {
        REACT_APP_AUTH_CLIENT_ID        = aws_cognito_user_pool_client.app["dashboard"].id
        REACT_APP_ROUTE_IMAGES_BASE_URL = "https://images.${var.domain}"
        REACT_APP_LANDING_URL           = local.policies_url
      })
    }
    admin = {
      hosts   = ["admin.${var.domain}"]
      frame   = "DENY"
      headers = { "Referrer-Policy" = "no-referrer" }
      noindex = true
      env = merge(local.app_env, {
        REACT_APP_AUTH_CLIENT_ID = aws_cognito_user_pool_client.app["admin"].id
        REACT_APP_DASHBOARD_URL  = "https://app.${var.domain}"
      })
    }
    landing = {
      kind    = "pages"
      hosts   = [var.domain, "www.${var.domain}"]
      frame   = "SAMEORIGIN"
      headers = { "X-XSS-Protection" = "1; mode=block" }
      noindex = false
      env = {
        REACT_APP_DASHBOARD_URL = "https://app.${var.domain}"
        REACT_APP_SALES_EMAIL   = var.sales_email
        REACT_APP_DOCS_URL      = "https://docs.${var.domain}"

        REACT_APP_GA_MEASUREMENT_ID = var.ga_measurement_id
      }
    }
    docs = {
      kind    = "pages"
      hosts   = ["docs.${var.domain}"]
      frame   = "SAMEORIGIN"
      headers = {}
      noindex = false
      env = {
        REACT_APP_DASHBOARD_URL = "https://app.${var.domain}"
        REACT_APP_PROXY_API_URL = "https://api.${var.domain}"
        REACT_APP_LANDING_URL   = local.policies_url
      }
    }
  }

  # Without it, the dashboard and the guide leave their links out.
  policies_url = var.policies_published ? "https://${var.domain}" : ""
}

module "site" {
  for_each        = local.sites
  source          = "../site"
  kind            = lookup(each.value, "kind", "app")
  name            = "${local.prefix}-${each.key}"
  bucket          = "${local.prefix}-${each.key}-${local.account}"
  hosts           = each.value.hosts
  certificate_arn = aws_acm_certificate_validation.this.certificate_arn
  frame_options   = each.value.frame
  headers         = each.value.headers
  noindex         = each.value.noindex
  env             = each.value.env
  protected       = var.protected
}

# ── Route images ─────────────────────────────────────────────────────────

resource "aws_cloudfront_origin_access_control" "images" {
  name                              = "${local.prefix}-images"
  origin_access_control_origin_type = "s3"
  signing_behavior                  = "always"
  signing_protocol                  = "sigv4"
}

# The dashboard asks for /route-images/<owner>/<route>/fav.ico, the path
# images have on Hetzner.
resource "aws_cloudfront_function" "images" {
  name    = "${local.prefix}-images"
  runtime = "cloudfront-js-2.0"
  code    = <<-JS
    function handler(event) {
      var request = event.request;
      request.uri = request.uri.replace(/^\/route-images\//, '/');
      return request;
    }
  JS
}

# Like Managed-CachingOptimized, but `t` and `v` count: the dashboard changes
# them when an icon or a logo was replaced at the same address.
resource "aws_cloudfront_cache_policy" "images" {
  name        = "${local.prefix}-images"
  min_ttl     = 1
  default_ttl = 86400
  max_ttl     = 31536000

  parameters_in_cache_key_and_forwarded_to_origin {
    enable_accept_encoding_brotli = true
    enable_accept_encoding_gzip   = true
    cookies_config {
      cookie_behavior = "none"
    }
    headers_config {
      header_behavior = "none"
    }
    query_strings_config {
      query_string_behavior = "whitelist"
      query_strings {
        items = ["t", "v"]
      }
    }
  }
}

# With CORS, because the QR designer reads the saved logo with a script.
data "aws_cloudfront_response_headers_policy" "images" {
  name = "Managed-CORS-and-SecurityHeadersPolicy"
}

resource "aws_cloudfront_distribution" "images" {
  enabled         = true
  comment         = "${local.prefix} route images"
  aliases         = ["images.${var.domain}"]
  price_class     = "PriceClass_100"
  http_version    = "http2and3"
  is_ipv6_enabled = true

  origin {
    origin_id                = "images"
    domain_name              = aws_s3_bucket.this["images"].bucket_regional_domain_name
    origin_access_control_id = aws_cloudfront_origin_access_control.images.id
  }

  default_cache_behavior {
    target_origin_id           = "images"
    viewer_protocol_policy     = "redirect-to-https"
    allowed_methods            = ["GET", "HEAD"]
    cached_methods             = ["GET", "HEAD"]
    compress                   = true
    cache_policy_id            = aws_cloudfront_cache_policy.images.id
    response_headers_policy_id = data.aws_cloudfront_response_headers_policy.images.id
    function_association {
      event_type   = "viewer-request"
      function_arn = aws_cloudfront_function.images.arn
    }
  }

  restrictions {
    geo_restriction {
      restriction_type = "none"
    }
  }

  viewer_certificate {
    acm_certificate_arn      = aws_acm_certificate_validation.this.certificate_arn
    ssl_support_method       = "sni-only"
    minimum_protocol_version = "TLSv1.2_2021"
  }
}

# ── Certificate and names ────────────────────────────────────────────────

locals {
  hosts = ["www", "app", "admin", "api", "images", "auth", "docs"]
}

resource "aws_acm_certificate" "this" {
  domain_name               = var.domain
  subject_alternative_names = [for host in local.hosts : "${host}.${var.domain}"]
  validation_method         = "DNS"

  lifecycle {
    create_before_destroy = true
    precondition {
      condition     = local.region == "us-east-1"
      error_message = "CloudFront accepts certificates from us-east-1 only."
    }
  }
}

resource "aws_route53_record" "certificate" {
  # By name, which is known before the certificate exists.
  for_each        = toset(concat([var.domain], [for host in local.hosts : "${host}.${var.domain}"]))
  zone_id         = var.zone_id
  name            = one([for option in aws_acm_certificate.this.domain_validation_options : option.resource_record_name if option.domain_name == each.key])
  type            = one([for option in aws_acm_certificate.this.domain_validation_options : option.resource_record_type if option.domain_name == each.key])
  records         = [one([for option in aws_acm_certificate.this.domain_validation_options : option.resource_record_value if option.domain_name == each.key])]
  ttl             = 60
  allow_overwrite = true
}

resource "aws_acm_certificate_validation" "this" {
  certificate_arn         = aws_acm_certificate.this.arn
  validation_record_fqdns = [for record in aws_route53_record.certificate : record.fqdn]
}

locals {
  names = merge(
    { for host in local.sites.dashboard.hosts : host => module.site["dashboard"].address },
    { for host in local.sites.admin.hosts : host => module.site["admin"].address },
    { for host in local.sites.landing.hosts : host => module.site["landing"].address },
    { for host in local.sites.docs.hosts : host => module.site["docs"].address },
    {
      "images.${var.domain}" = { name = aws_cloudfront_distribution.images.domain_name, zone_id = aws_cloudfront_distribution.images.hosted_zone_id }
      "api.${var.domain}"    = { name = aws_lb.api.dns_name, zone_id = aws_lb.api.zone_id }
    },
  )
}

resource "aws_route53_record" "public" {
  for_each = var.publish_dns ? local.names : {}
  zone_id  = var.zone_id
  name     = each.key
  type     = "A"
  alias {
    name                   = each.value.name
    zone_id                = each.value.zone_id
    evaluate_target_health = false
  }
}

# Link domains below the environment's own domain. Others are pointed at the
# router's addresses where they are managed.
resource "aws_route53_record" "shared_domain" {
  for_each = toset([for name in var.shared_domains : name if var.publish_dns && endswith(name, ".${var.domain}")])
  zone_id  = var.zone_id
  name     = each.key
  type     = "A"
  ttl      = 300
  records  = [for zone in var.zones : aws_eip.router[zone].public_ip]
}

# ── Email ────────────────────────────────────────────────────────────────

resource "aws_sesv2_email_identity" "this" {
  email_identity = var.domain
  dkim_signing_attributes {
    next_signing_key_length = "RSA_2048_BIT"
  }
}

resource "aws_route53_record" "email" {
  count   = 3
  zone_id = var.zone_id
  name    = "${aws_sesv2_email_identity.this.dkim_signing_attributes[0].tokens[count.index]}._domainkey.${var.domain}"
  type    = "CNAME"
  ttl     = 600
  records = ["${aws_sesv2_email_identity.this.dkim_signing_attributes[0].tokens[count.index]}.dkim.amazonses.com"]
}
