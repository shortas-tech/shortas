# The dev environment, except its ECS services. Values only: what they mean is
# in modules/platform/variables.tf.

terraform {
  required_version = ">= 1.11"
  required_providers {
    aws = {
      source  = "hashicorp/aws"
      version = "~> 6.75"
    }
    random = {
      source  = "hashicorp/random"
      version = "~> 3.7"
    }
  }

  # terraform init -backend-config=bucket=<the state_bucket output of bootstrap>
  backend "s3" {
    key          = "dev/platform.tfstate"
    region       = "us-east-1"
    encrypt      = true
    use_lockfile = true
  }
}

provider "aws" {
  region = "us-east-1"
  default_tags {
    tags = { Project = "shortas", Environment = "dev", ManagedBy = "terraform" }
  }
}

variable "domain" {
  type = string
}

variable "zone_id" {
  type = string
}

variable "shared_domains" {
  type = list(string)
}

variable "policies_published" {
  type    = bool
  default = false
}

variable "terms_version" {
  type    = string
  default = ""
}

variable "ga_measurement_id" {
  type    = string
  default = ""
}

variable "test_link" {
  type    = string
  default = ""
}

module "platform" {
  source         = "../../../modules/platform"
  environment    = "dev"
  domain         = var.domain
  zone_id        = var.zone_id
  shared_domains = var.shared_domains
  email_from     = "no-reply@${var.domain}"
  publish_dns    = true

  # "Release to AWS" in GitHub Actions. Starts by hand only.
  github_subject = "repo:shortas-tech@367052129/shortas@1490158019"

  zones            = ["us-east-1a", "us-east-1b"]
  front_cidr       = "10.30.0.0/16"
  backend_cidr     = "10.40.0.0/16"
  highly_available = false
  protected        = false
  kinesis_shards   = 1
  allow_exec       = true

  log_retention_days = 14
  test_link          = var.test_link

  policies_published = var.policies_published
  terms_version      = var.terms_version
  ga_measurement_id  = var.ga_measurement_id

  sizes = {
    database_min_capacity = 0.5
    database_max_capacity = 4
    cache_node            = "cache.t4g.micro"
    broker_instance       = "mq.m7g.medium"
    search_instance       = "t3.small.search"
    search_volume_gb      = 10
    clickhouse_instance   = "r7i.large"
    clickhouse_volume_gb  = 50
  }
}

