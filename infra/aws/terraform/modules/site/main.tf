# A website: files in a private bucket, served by CloudFront.

variable "kind" {
  description = "\"app\" answers every address with index.html. \"pages\" has a file for each address, and 404.html for the others."
  type        = string
  default     = "app"
  validation {
    condition     = contains(["app", "pages"], var.kind)
    error_message = "kind must be app or pages."
  }
}

variable "name" {
  type = string
}

variable "bucket" {
  type = string
}

variable "hosts" {
  type = list(string)
}

variable "certificate_arn" {
  type = string
}

variable "frame_options" {
  type = string
}

variable "headers" {
  description = "Security headers besides X-Frame-Options and X-Content-Type-Options."
  type        = map(string)
}

variable "noindex" {
  description = "Ask search engines to stay away."
  type        = bool
}

variable "env" {
  description = "Settings the app reads from /env.js."
  type        = map(string)
}

variable "protected" {
  description = "Refuse to delete the bucket while it holds files."
  type        = bool
}

locals {
  # Browser caching by path. The first that matches counts.
  caching = {
    page   = "no-cache"                            # HTML, or a release would not be noticed
    env    = "no-store"                            # settings
    static = "public, max-age=31536000, immutable" # built files have a hash in their name
    icon   = "public, max-age=86400"               # fixed names
  }
  paths = {
    app = [
      { path = "/env.js", kind = "env" },
      { path = "/static/*", kind = "static" },
      { path = "/*.png", kind = "icon" },
      { path = "/*.ico", kind = "icon" },
      { path = "/*.svg", kind = "icon" },
      { path = "/manifest.json", kind = "icon" },
    ]
    pages = [
      { path = "/env.js", kind = "env" },
      { path = "/_astro/*", kind = "static" },
      { path = "/static/*", kind = "static" },
      { path = "/*.png", kind = "icon" },
      { path = "/*.ico", kind = "icon" },
      { path = "/*.svg", kind = "icon" },
      { path = "/manifest.json", kind = "icon" },
    ]
  }[var.kind]
}

resource "aws_s3_bucket" "this" {
  bucket        = var.bucket
  force_destroy = !var.protected
}

resource "aws_s3_bucket_public_access_block" "this" {
  bucket                  = aws_s3_bucket.this.id
  block_public_acls       = true
  block_public_policy     = true
  ignore_public_acls      = true
  restrict_public_buckets = true
}

resource "aws_s3_bucket_server_side_encryption_configuration" "this" {
  bucket = aws_s3_bucket.this.id
  rule {
    apply_server_side_encryption_by_default {
      sse_algorithm = "AES256"
    }
  }
}

resource "aws_s3_bucket_policy" "this" {
  bucket     = aws_s3_bucket.this.id
  depends_on = [aws_s3_bucket_public_access_block.this]
  policy = jsonencode({
    Version = "2012-10-17"
    Statement = [
      {
        Sid       = "TlsOnly"
        Effect    = "Deny"
        Principal = "*"
        Action    = "s3:*"
        Resource  = [aws_s3_bucket.this.arn, "${aws_s3_bucket.this.arn}/*"]
        Condition = { Bool = { "aws:SecureTransport" = "false" } }
      },
      {
        # Listing makes S3 answer 404 instead of 403 for a missing file.
        Sid       = "Distribution"
        Effect    = "Allow"
        Principal = { Service = "cloudfront.amazonaws.com" }
        Action    = ["s3:GetObject", "s3:ListBucket"]
        Resource  = [aws_s3_bucket.this.arn, "${aws_s3_bucket.this.arn}/*"]
        Condition = { StringEquals = { "AWS:SourceArn" = aws_cloudfront_distribution.this.arn } }
      },
    ]
  })
}

resource "aws_s3_object" "env" {
  bucket        = aws_s3_bucket.this.id
  key           = "env.js"
  content_type  = "application/javascript"
  cache_control = local.caching.env
  # jsonencode escapes "<", so a value can't end a script either.
  content = "window.__APP_ENV__ = ${jsonencode(var.env)};\n"
}

resource "aws_cloudfront_origin_access_control" "this" {
  name                              = var.name
  origin_access_control_origin_type = "s3"
  signing_behavior                  = "always"
  signing_protocol                  = "sigv4"
}

resource "aws_cloudfront_function" "pages" {
  name    = "${var.name}-pages"
  runtime = "cloudfront-js-2.0"
  comment = var.kind == "app" ? "Serves the app for every address that is not a file" : "Finds the file of each page"
  code    = file("${path.module}/${var.kind}.js")
}

data "aws_cloudfront_cache_policy" "optimized" {
  name = "Managed-CachingOptimized"
}

data "aws_cloudfront_cache_policy" "disabled" {
  name = "Managed-CachingDisabled"
}

resource "aws_cloudfront_response_headers_policy" "this" {
  for_each = local.caching
  name     = "${var.name}-${each.key}"

  security_headers_config {
    content_type_options {
      override = true
    }
    frame_options {
      frame_option = var.frame_options
      override     = true
    }
    dynamic "referrer_policy" {
      for_each = compact([lookup(var.headers, "Referrer-Policy", "")])
      content {
        referrer_policy = referrer_policy.value
        override        = true
      }
    }
    dynamic "xss_protection" {
      for_each = contains(keys(var.headers), "X-XSS-Protection") ? [1] : []
      content {
        protection = true
        mode_block = true
        override   = true
      }
    }
  }

  custom_headers_config {
    items {
      header   = "Cache-Control"
      value    = each.value
      override = true
    }
    dynamic "items" {
      for_each = var.noindex ? [1] : []
      content {
        header   = "X-Robots-Tag"
        value    = "noindex, nofollow"
        override = true
      }
    }
  }
}

resource "aws_cloudfront_distribution" "this" {
  enabled             = true
  comment             = var.name
  aliases             = var.hosts
  default_root_object = "index.html"
  price_class         = "PriceClass_100"
  http_version        = "http2and3"
  is_ipv6_enabled     = true

  origin {
    origin_id                = "files"
    domain_name              = aws_s3_bucket.this.bucket_regional_domain_name
    origin_access_control_id = aws_cloudfront_origin_access_control.this.id
  }

  default_cache_behavior {
    target_origin_id           = "files"
    viewer_protocol_policy     = "redirect-to-https"
    allowed_methods            = ["GET", "HEAD"]
    cached_methods             = ["GET", "HEAD"]
    compress                   = true
    cache_policy_id            = data.aws_cloudfront_cache_policy.optimized.id
    response_headers_policy_id = aws_cloudfront_response_headers_policy.this["page"].id
    function_association {
      event_type   = "viewer-request"
      function_arn = aws_cloudfront_function.pages.arn
    }
  }

  dynamic "ordered_cache_behavior" {
    for_each = local.paths
    content {
      path_pattern               = ordered_cache_behavior.value.path
      target_origin_id           = "files"
      viewer_protocol_policy     = "redirect-to-https"
      allowed_methods            = ["GET", "HEAD"]
      cached_methods             = ["GET", "HEAD"]
      compress                   = true
      cache_policy_id            = ordered_cache_behavior.value.kind == "env" ? data.aws_cloudfront_cache_policy.disabled.id : data.aws_cloudfront_cache_policy.optimized.id
      response_headers_policy_id = aws_cloudfront_response_headers_policy.this[ordered_cache_behavior.value.kind].id
    }
  }

  dynamic "custom_error_response" {
    for_each = var.kind == "pages" ? [1] : []
    content {
      error_code            = 404
      response_code         = 404
      response_page_path    = "/404.html"
      error_caching_min_ttl = 10
    }
  }

  restrictions {
    geo_restriction {
      restriction_type = "none"
    }
  }

  viewer_certificate {
    acm_certificate_arn      = var.certificate_arn
    ssl_support_method       = "sni-only"
    minimum_protocol_version = "TLSv1.2_2021"
  }
}

output "bucket" {
  value = aws_s3_bucket.this.bucket
}

output "distribution_id" {
  value = aws_cloudfront_distribution.this.id
}

output "address" {
  value = { name = aws_cloudfront_distribution.this.domain_name, zone_id = aws_cloudfront_distribution.this.hosted_zone_id }
}
