# Everything of an environment that a release doesn't change: networks, data
# stores, public entry, sites, roles and secrets. ECS services are in
# modules/services.

data "aws_region" "current" {}
data "aws_caller_identity" "current" {}

locals {
  prefix  = "shortas-${var.environment}"
  region  = data.aws_region.current.region
  account = data.aws_caller_identity.current.account_id

  # Names of deleted secrets stay taken for this long.
  secret_recovery_days = var.protected ? 30 : 0

  aws_endpoints = setunion(
    ["ecr.api", "ecr.dkr", "logs", "secretsmanager", "kinesis-streams"],
    var.allow_exec ? ["ssmmessages"] : [],
  )
}

module "front" {
  source                     = "../network"
  name                       = "${local.prefix}-front"
  cidr                       = var.front_cidr
  zones                      = var.zones
  highly_available           = var.highly_available
  interface_endpoints        = local.aws_endpoints
  endpoint_security_group_id = aws_security_group.other["front-aws"].id
}

module "backend" {
  source                     = "../network"
  name                       = "${local.prefix}-backend"
  cidr                       = var.backend_cidr
  zones                      = var.zones
  highly_available           = var.highly_available
  interface_endpoints        = local.aws_endpoints
  endpoint_security_group_id = aws_security_group.other["backend-aws"].id
}
