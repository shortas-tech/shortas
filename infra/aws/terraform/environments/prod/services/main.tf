# The ECS services of prod. This is all a release changes.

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
    key          = "prod/services.tfstate"
    region       = "us-east-1"
    encrypt      = true
    use_lockfile = true
  }
}

provider "aws" {
  region = "us-east-1"
  default_tags {
    tags = { Project = "shortas", Environment = "prod", ManagedBy = "terraform" }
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
  key    = "prod/platform.json"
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

  acme_directory = "https://acme-v02.api.letsencrypt.org/directory"
  acme_email     = "admin@${local.platform.domain}"

  sizes = {
    "click-router"         = { cpu = 1024, memory = 2048, count_min = 3, count_max = 20 }
    "pages"                = { count_min = 2 }
    "api"                  = { cpu = 1024, memory = 2048, count_min = 2, count_max = 10 }
    "click-router-api"     = { cpu = 512, memory = 1024, count_min = 2, count_max = 6 }
    "click-aggregator-api" = { cpu = 512, memory = 1024, count_min = 2, count_max = 6 }
    "click-tracker"        = { cpu = 1024, memory = 2048 }
    "click-aggregator"     = { cpu = 1024, memory = 2048 }
  }
}

output "task_definitions" {
  value = module.services.task_definitions
}
