# What an environment needs besides its servers, which are ordered by hand: two
# load balancers, buckets for images, old clicks and logs, and DNS.

locals {
  labels = { environment = var.name }

  # Ports of the servers: short links go to Click Router, our own names to Traefik.
  entries = {
    links = { 80 = 30080, 443 = 30443 }
    names = { 80 = 31080, 443 = 31443 }
  }
  services = merge([for entry, ports in local.entries : {
    for port, target in ports : "${entry}-${port}" => { entry = entry, port = tonumber(port), target = target }
  }]...)
  targets = merge([for entry in keys(local.entries) : {
    for server, address in var.servers : "${entry}-${server}" => { entry = entry, address = address }
  }]...)

  hosts = merge(
    { for name in concat([var.domain], [for part in ["www", "app", "api", "auth", "docs", "admin", "images"] : "${part}.${var.domain}"]) : name => "names" },
    { for name in var.short_link_names : name => "links" },
  )
  records = merge([for host, entry in local.hosts : {
    "${host} A"    = { host = host, type = "A", value = hcloud_load_balancer.this[entry].ipv4 }
    "${host} AAAA" = { host = host, type = "AAAA", value = hcloud_load_balancer.this[entry].ipv6 }
  }]...)
}

# Customers' domains point at the address of "links", so it must never change.
resource "hcloud_load_balancer" "this" {
  for_each           = local.entries
  name               = "${var.name}-${each.key}"
  load_balancer_type = var.load_balancer_type
  location           = var.location
  delete_protection  = var.protected
  labels             = local.labels
  algorithm {
    type = "least_connections"
  }
}

resource "hcloud_load_balancer_service" "this" {
  for_each         = local.services
  load_balancer_id = hcloud_load_balancer.this[each.value.entry].id
  protocol         = "tcp"
  listen_port      = each.value.port
  destination_port = each.value.target
  proxyprotocol    = true

  # Asks the server, not a copy of a service: any server reaches any copy, so a
  # dead copy would take healthy servers out.
  health_check {
    protocol = "tcp"
    port     = 10256
    interval = 3
    timeout  = 2
    retries  = 3
  }
}

resource "hcloud_load_balancer_target" "this" {
  for_each         = local.targets
  load_balancer_id = hcloud_load_balancer.this[each.value.entry].id
  type             = "ip"
  ip               = each.value.address
}

resource "minio_s3_bucket" "this" {
  for_each = toset(["images", "clicks", "logs"])
  bucket   = "${var.name}-${each.key}"
  acl      = "private"
  # Otherwise only empty buckets can be deleted.
  force_destroy = !var.protected
}

# Browsers show images straight from the bucket, but can't list it.
resource "minio_s3_bucket_policy" "images" {
  bucket = minio_s3_bucket.this["images"].bucket
  policy = jsonencode({
    Version = "2012-10-17"
    Statement = [{
      Effect    = "Allow"
      Principal = { AWS = ["*"] }
      Action    = ["s3:GetObject"]
      Resource  = ["arn:aws:s3:::${minio_s3_bucket.this["images"].bucket}/*"]
    }]
  })
}

# The dashboard uploads images from the browser.
resource "minio_s3_bucket_cors" "images" {
  bucket = minio_s3_bucket.this["images"].bucket
  cors_rule {
    id              = "dashboard"
    allowed_origins = ["https://app.${var.domain}"]
    allowed_methods = ["GET", "PUT"]
    allowed_headers = ["*"]
  }
}

resource "minio_s3_bucket_lifecycle" "this" {
  for_each = minio_s3_bucket.this
  bucket   = each.value.bucket
  rule {
    id = "unfinished-uploads"
    abort_incomplete_multipart_upload {
      days_after_initiation = 1
    }
  }
}

resource "hcloud_zone" "this" {
  count             = var.dns_zone == "" ? 0 : 1
  name              = var.dns_zone
  mode              = "primary"
  ttl               = 3600
  delete_protection = var.protected
  labels            = local.labels
}

resource "hcloud_zone_rrset" "this" {
  for_each          = var.dns_zone == "" ? {} : local.records
  zone              = hcloud_zone.this[0].name
  name              = each.value.host == var.dns_zone ? "@" : trimsuffix(each.value.host, ".${var.dns_zone}")
  type              = each.value.type
  ttl               = 300
  records           = [{ value = each.value.value }]
  change_protection = var.protected
}

# Hetzner's protection doesn't stop Terraform, which lifts it first. This does:
# a plan that deletes or replaces any of these would have to replace this too.
resource "terraform_data" "protected" {
  count = var.protected ? 1 : 0
  triggers_replace = [
    { for key, balancer in hcloud_load_balancer.this : key => balancer.id },
    { for key, bucket in minio_s3_bucket.this : key => bucket.id },
  ]
  lifecycle {
    prevent_destroy = true
  }
}
