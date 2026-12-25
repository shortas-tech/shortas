# What the environments need before they can be created: the bucket for
# Terraform's own state, the domains' DNS zones, and what exists once per AWS
# account. Applied once per account, by hand. Its own small state stays on the operator's
# machine: see the README.

terraform {
  required_version = ">= 1.11"
  required_providers {
    aws = {
      source  = "hashicorp/aws"
      version = "~> 6.75"
    }
  }
}

variable "region" {
  type    = string
  default = "us-east-1"
}

variable "create_opensearch_role" {
  description = "Create the service-linked role OpenSearch needs to join a VPC. Turn off if the account has it already."
  type        = bool
  default     = true
}

variable "domains" {
  description = "Domains of the environments, such as dev.example.com. Each gets a DNS zone, whose name servers must be entered where the parent domain is managed."
  type        = set(string)
}

provider "aws" {
  region = var.region
  default_tags {
    tags = { Project = "shortas", ManagedBy = "terraform" }
  }
}

data "aws_caller_identity" "current" {}

resource "aws_s3_bucket" "state" {
  bucket = "shortas-terraform-state-${data.aws_caller_identity.current.account_id}"
  lifecycle {
    prevent_destroy = true
  }
}

resource "aws_s3_bucket_versioning" "state" {
  bucket = aws_s3_bucket.state.id
  versioning_configuration {
    status = "Enabled"
  }
}

# State contains generated passwords.
resource "aws_s3_bucket_server_side_encryption_configuration" "state" {
  bucket = aws_s3_bucket.state.id
  rule {
    apply_server_side_encryption_by_default {
      sse_algorithm = "aws:kms"
    }
    bucket_key_enabled = true
  }
}

resource "aws_s3_bucket_public_access_block" "state" {
  bucket                  = aws_s3_bucket.state.id
  block_public_acls       = true
  block_public_policy     = true
  ignore_public_acls      = true
  restrict_public_buckets = true
}

resource "aws_s3_bucket_policy" "state" {
  bucket     = aws_s3_bucket.state.id
  depends_on = [aws_s3_bucket_public_access_block.state]
  policy = jsonencode({
    Version = "2012-10-17"
    Statement = [{
      Sid       = "TlsOnly"
      Effect    = "Deny"
      Principal = "*"
      Action    = "s3:*"
      Resource  = [aws_s3_bucket.state.arn, "${aws_s3_bucket.state.arn}/*"]
      Condition = { Bool = { "aws:SecureTransport" = "false" } }
    }]
  })
}

resource "aws_iam_service_linked_role" "opensearch" {
  count            = var.create_opensearch_role ? 1 : 0
  aws_service_name = "opensearchservice.amazonaws.com"
}

# Lets GitHub's workflows prove which repository they run for. By itself it
# gives no access: that is in modules/platform/releases.tf.
resource "aws_iam_openid_connect_provider" "github" {
  url            = "https://token.actions.githubusercontent.com"
  client_id_list = ["sts.amazonaws.com"]
}

resource "aws_route53_zone" "environment" {
  for_each = var.domains
  name     = each.key
  # A new zone gets other name servers, which would have to be entered again.
  lifecycle {
    prevent_destroy = true
  }
}

output "zones" {
  description = "Zone IDs for the environments, and the name servers to enter at the parent domain."
  value       = { for domain, zone in aws_route53_zone.environment : domain => { zone_id = zone.zone_id, name_servers = zone.name_servers } }
}

output "state_bucket" {
  value = aws_s3_bucket.state.bucket
}
