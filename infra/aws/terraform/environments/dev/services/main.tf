# The ECS services of dev. This is all a release changes.

terraform {
  required_version = ">= 1.11"
  required_providers {
    aws = {
      source  = "hashicorp/aws"
      version = "~> 6.75"
    }
  }

  # terraform init -backend-config=bucket=<the state_bucket output of bootstrap>
  backend "s3" {
    key          = "dev/services.tfstate"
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

variable "state_bucket" {
  type = string
}

variable "image_tag" {
  type = string
}

# Written by the platform. Not its state, which has all passwords: releases
# from GitHub can't read that.
data "aws_s3_object" "platform" {
  bucket = var.state_bucket
  key    = "dev/platform.json"
}

locals {
  platform = jsondecode(data.aws_s3_object.platform.body)
}

module "services" {
  source            = "../../../modules/services"
  platform          = local.platform
  image_tag         = var.image_tag
  safe_browsing_tag = "1"
  metrics_agent_tag = "1"
  spot_workers      = true

  # Certificates that browsers don't trust, but without Let's Encrypt's limits.
  acme_directory = "https://acme-staging-v02.api.letsencrypt.org/directory"
  acme_email     = "admin@${local.platform.domain}"

  sizes = { for name in ["click-router", "pages", "api", "click-router-api", "click-aggregator-api"] : name => { count_min = 1 } }
}

output "task_definitions" {
  value = module.services.task_definitions
}
