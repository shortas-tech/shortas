# What makes a service itself: its roles, a security group and a log group.
# Security group rules are in modules/platform/connections.tf.

variable "environment" {
  type = string
}

variable "name" {
  type = string
}

variable "vpc_id" {
  type = string
}

variable "policy" {
  description = "Statements of the service's own role. Empty for none."
  type        = any
}

variable "secret_arns" {
  description = "Secrets ECS may read to start the service."
  type        = list(string)
}

variable "allow_exec" {
  description = "Allow opening a shell in the service's tasks."
  type        = bool
}

variable "log_retention_days" {
  type = number
}

locals {
  id = "shortas-${var.environment}-${var.name}"
  tasks = jsonencode({
    Version = "2012-10-17"
    Statement = [{
      Effect    = "Allow"
      Action    = "sts:AssumeRole"
      Principal = { Service = "ecs-tasks.amazonaws.com" }
    }]
  })
  exec = var.allow_exec ? [{
    Sid      = "Shell"
    Effect   = "Allow"
    Action   = ["ssmmessages:CreateControlChannel", "ssmmessages:CreateDataChannel", "ssmmessages:OpenControlChannel", "ssmmessages:OpenDataChannel"]
    Resource = ["*"]
  }] : []
  statements = concat([for statement in var.policy : { for key, value in statement : key => value }], local.exec)
}

resource "aws_security_group" "this" {
  name        = local.id
  description = "Tasks of ${var.name}"
  vpc_id      = var.vpc_id
  tags        = { Name = local.id }
}

resource "aws_cloudwatch_log_group" "this" {
  name              = "/shortas/${var.environment}/${var.name}"
  retention_in_days = var.log_retention_days
}

# The role the service's code runs under.
resource "aws_iam_role" "task" {
  name               = local.id
  assume_role_policy = local.tasks
}

resource "aws_iam_role_policy" "task" {
  count  = length(local.statements) > 0 ? 1 : 0
  name   = "access"
  role   = aws_iam_role.task.id
  policy = jsonencode({ Version = "2012-10-17", Statement = local.statements })
}

# The role ECS uses to start it: pull the image, read its secrets, write logs.
resource "aws_iam_role" "start" {
  name               = "${local.id}-start"
  assume_role_policy = local.tasks
}

resource "aws_iam_role_policy" "start" {
  name = "start"
  role = aws_iam_role.start.id
  policy = jsonencode({
    Version = "2012-10-17"
    Statement = concat([
      { Effect = "Allow", Action = ["ecr:GetAuthorizationToken"], Resource = ["*"] },
      {
        Effect   = "Allow"
        Action   = ["ecr:BatchCheckLayerAvailability", "ecr:GetDownloadUrlForLayer", "ecr:BatchGetImage"]
        Resource = ["arn:aws:ecr:*:*:repository/shortas/*"]
      },
      { Effect = "Allow", Action = ["logs:CreateLogStream", "logs:PutLogEvents"], Resource = ["${aws_cloudwatch_log_group.this.arn}:*"] },
      ], length(var.secret_arns) > 0 ? [
      { Effect = "Allow", Action = ["secretsmanager:GetSecretValue"], Resource = var.secret_arns },
    ] : [])
  })
}

output "security_group_id" {
  value = aws_security_group.this.id
}

output "task_role_arn" {
  value = aws_iam_role.task.arn
}

output "start_role_name" {
  value = aws_iam_role.start.name
}

output "start_role_arn" {
  value = aws_iam_role.start.arn
}

output "log_group" {
  value = aws_cloudwatch_log_group.this.name
}
