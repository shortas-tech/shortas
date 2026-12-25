# What infra/aws/scripts/release.sh works with.

locals {
  state_bucket = "shortas-terraform-state-${local.account}" # of bootstrap

  # Besides the administrator's, which is below.
  db_setup_secrets = [for service in concat(keys(local.database_users), ["click-aggregator-api"]) : aws_secretsmanager_secret.service[service].arn]

  # The task that prepares the databases. The release adds the image's tag.
  db_setup = {
    subnets        = module.backend.private_subnet_ids
    security_group = module.identity["db-setup"].security_group_id
    log_group      = module.identity["db-setup"].log_group
    task = {
      family                  = "${local.prefix}-db-setup"
      requiresCompatibilities = ["FARGATE"]
      networkMode             = "awsvpc"
      cpu                     = "256"
      memory                  = "512"
      taskRoleArn             = module.identity["db-setup"].task_role_arn
      executionRoleArn        = module.identity["db-setup"].start_role_arn
      containerDefinitions = [{
        name      = "db-setup"
        image     = aws_ecr_repository.this["db-setup"].repository_url
        essential = true
        environment = [
          { name = "PGHOST", value = aws_rds_cluster.this.endpoint },
          { name = "PGDATABASE", value = aws_rds_cluster.this.database_name },
          { name = "CLICKHOUSE_HOST", value = aws_route53_record.clickhouse.name },
        ]
        secrets = [for name, from in {
          PGUSER                 = "${aws_rds_cluster.this.master_user_secret[0].secret_arn}:username::"
          PGPASSWORD             = "${aws_rds_cluster.this.master_user_secret[0].secret_arn}:password::"
          API_PASSWORD           = "${aws_secretsmanager_secret.service["api"].arn}:APP__DATABASE__PASSWORD::"
          NOTIFICATIONS_PASSWORD = "${aws_secretsmanager_secret.service["notification-worker"].arn}:APP__DATABASE__PASSWORD::"
          BILLING_PASSWORD       = "${aws_secretsmanager_secret.service["billing-sync"].arn}:APP__DATABASE__PASSWORD::"
          CLICKHOUSE_PASSWORD    = "${aws_secretsmanager_secret.service["click-aggregator-api"].arn}:APP__CLICKHOUSE__PASSWORD::"
        } : { name = name, valueFrom = from }]
        logConfiguration = {
          logDriver = "awslogs"
          options = {
            "awslogs-group"         = module.identity["db-setup"].log_group
            "awslogs-region"        = local.region
            "awslogs-stream-prefix" = "task"
          }
        }
      }]
    }
  }
}

# The only role besides operators that can read the administrator's password.
# Not in the identity, which the database's own security group rules need.
resource "aws_iam_role_policy" "db_setup_administrator" {
  name = "database-administrator"
  role = module.identity["db-setup"].start_role_name
  policy = jsonencode({
    Version = "2012-10-17"
    Statement = [{
      Effect   = "Allow"
      Action   = ["secretsmanager:GetSecretValue"]
      Resource = [aws_rds_cluster.this.master_user_secret[0].secret_arn]
    }]
  })
}

# For the services' Terraform and the release. No secrets: those are only in
# this environment's state, which releases from GitHub can't read.
resource "aws_s3_object" "for_releases" {
  bucket       = local.state_bucket
  key          = "${var.environment}/platform.json"
  content_type = "application/json"
  content      = jsonencode(local.for_releases)
}

# ── GitHub ───────────────────────────────────────────────────────────────
# Two roles without stored keys. `plan` only looks. `release` changes the
# services, sites and templates, and can't change the platform. It can start
# tasks as any service though, so whoever may use it can reach their data:
# that is why `prod` needs an approval in GitHub first.

locals {
  github_issuer = "token.actions.githubusercontent.com"
  in_region     = "${local.region}:${local.account}"
  ecs           = "arn:aws:ecs:${local.in_region}"

  plan_statements = [
    {
      Sid      = "ReadServicesState"
      Effect   = "Allow"
      Action   = ["s3:GetObject", "s3:GetObjectTagging"]
      Resource = ["arn:aws:s3:::${local.state_bucket}/${var.environment}/services.tfstate", "arn:aws:s3:::${local.state_bucket}/${var.environment}/platform.json"]
    },
    {
      Sid       = "FindState"
      Effect    = "Allow"
      Action    = ["s3:ListBucket"]
      Resource  = ["arn:aws:s3:::${local.state_bucket}"]
      Condition = { StringLike = { "s3:prefix" = ["${var.environment}/services.tfstate*", "${var.environment}/platform.json"] } }
    },
    {
      # These don't support limits, or only for some calls.
      Sid    = "Look"
      Effect = "Allow"
      Action = [
        "ecs:DescribeTaskDefinition", "ecs:DescribeServices", "ecs:DescribeTasks", "ecs:ListTasks", "ecs:ListTagsForResource",
        "servicediscovery:GetService", "servicediscovery:ListTagsForResource", "servicediscovery:GetOperation",
        "application-autoscaling:DescribeScalableTargets", "application-autoscaling:DescribeScalingPolicies", "application-autoscaling:ListTagsForResource",
        "cloudwatch:DescribeAlarms", "cloudwatch:ListTagsForResource",
      ]
      Resource = ["*"]
    },
  ]

  release_statements = concat(local.plan_statements, [
    {
      Sid      = "WriteServicesState"
      Effect   = "Allow"
      Action   = ["s3:GetObject", "s3:PutObject", "s3:DeleteObject"]
      Resource = ["arn:aws:s3:::${local.state_bucket}/${var.environment}/services.tfstate", "arn:aws:s3:::${local.state_bucket}/${var.environment}/services.tfstate.tflock"]
    },
    { Sid = "SignInToRegistry", Effect = "Allow", Action = ["ecr:GetAuthorizationToken"], Resource = ["*"] },
    {
      Sid    = "CopyImages"
      Effect = "Allow"
      Action = [
        "ecr:BatchCheckLayerAvailability", "ecr:BatchGetImage", "ecr:DescribeImages", "ecr:GetDownloadUrlForLayer",
        "ecr:InitiateLayerUpload", "ecr:UploadLayerPart", "ecr:CompleteLayerUpload", "ecr:PutImage",
      ]
      Resource = [for repository in aws_ecr_repository.this : repository.arn]
    },
    {
      Sid      = "TaskDefinitions"
      Effect   = "Allow"
      Action   = ["ecs:RegisterTaskDefinition", "ecs:DeregisterTaskDefinition", "ecs:TagResource"]
      Resource = ["*"]
    },
    {
      Sid      = "RunServices"
      Effect   = "Allow"
      Action   = ["ecs:CreateService", "ecs:UpdateService", "ecs:DeleteService", "ecs:RunTask", "ecs:StopTask"]
      Resource = ["${local.ecs}:service/${local.prefix}/*", "${local.ecs}:task/${local.prefix}/*", "${local.ecs}:task-definition/${local.prefix}-*:*"]
    },
    {
      Sid       = "StartAsServices"
      Effect    = "Allow"
      Action    = ["iam:PassRole"]
      Resource  = flatten([for identity in module.identity : [identity.task_role_arn, identity.start_role_arn]])
      Condition = { StringEquals = { "iam:PassedToService" = "ecs-tasks.amazonaws.com" } }
    },
    {
      Sid    = "FindServices"
      Effect = "Allow"
      Action = ["servicediscovery:CreateService", "servicediscovery:UpdateService", "servicediscovery:DeleteService", "servicediscovery:TagResource"]
      Resource = concat(
        ["arn:aws:servicediscovery:${local.in_region}:service/*"],
        [for namespace in aws_service_discovery_private_dns_namespace.this : namespace.arn],
      )
    },
    {
      Sid    = "ScaleServices"
      Effect = "Allow"
      Action = [
        "application-autoscaling:RegisterScalableTarget", "application-autoscaling:DeregisterScalableTarget",
        "application-autoscaling:PutScalingPolicy", "application-autoscaling:DeleteScalingPolicy", "application-autoscaling:TagResource",
      ]
      Resource = ["arn:aws:application-autoscaling:${local.in_region}:scalable-target/*"]
    },
    {
      # The services' own, and those that Application Auto Scaling makes with
      # the caller's rights. Not the platform's.
      Sid    = "ServiceAlarms"
      Effect = "Allow"
      Action = ["cloudwatch:PutMetricAlarm", "cloudwatch:DeleteAlarms", "cloudwatch:TagResource", "cloudwatch:UntagResource"]
      Resource = [
        "arn:aws:cloudwatch:${local.in_region}:alarm:${local.prefix}-services-*",
        "arn:aws:cloudwatch:${local.in_region}:alarm:TargetTracking-service/${local.prefix}/*",
      ]
    },
    {
      Sid       = "FirstScaledService"
      Effect    = "Allow"
      Action    = ["iam:CreateServiceLinkedRole"]
      Resource  = ["arn:aws:iam::${local.account}:role/aws-service-role/ecs.application-autoscaling.amazonaws.com/*"]
      Condition = { StringEquals = { "iam:AWSServiceName" = "ecs.application-autoscaling.amazonaws.com" } }
    },
    {
      Sid      = "ReadLogs"
      Effect   = "Allow"
      Action   = ["logs:FilterLogEvents", "logs:GetLogEvents"]
      Resource = ["arn:aws:logs:${local.in_region}:log-group:/shortas/${var.environment}/*"]
    },
    {
      Sid      = "PublishFiles"
      Effect   = "Allow"
      Action   = ["s3:GetObject", "s3:PutObject", "s3:DeleteObject"]
      Resource = concat([for site in module.site : "arn:aws:s3:::${site.bucket}/*"], ["${aws_s3_bucket.this["templates"].arn}/notification-templates/*"])
    },
    {
      Sid      = "ListFiles"
      Effect   = "Allow"
      Action   = ["s3:ListBucket"]
      Resource = concat([for site in module.site : "arn:aws:s3:::${site.bucket}"], [aws_s3_bucket.this["templates"].arn])
    },
    {
      # Settings of the sites are the platform's.
      Sid      = "KeepSiteSettings"
      Effect   = "Deny"
      Action   = ["s3:PutObject", "s3:DeleteObject"]
      Resource = [for site in module.site : "arn:aws:s3:::${site.bucket}/env.js"]
    },
    {
      Sid      = "ShowNewSites"
      Effect   = "Allow"
      Action   = ["cloudfront:CreateInvalidation", "cloudfront:GetInvalidation"]
      Resource = [for site in module.site : "arn:aws:cloudfront::${local.account}:distribution/${site.distribution_id}"]
    },
  ])

  # Role => the GitHub environment a job must run in.
  github_roles = { for role, environment in {
    plan    = "${var.environment}-plan"
    release = var.environment
  } : role => environment if var.github_subject != "" }

  github_policies = {
    plan    = jsonencode({ Version = "2012-10-17", Statement = local.plan_statements })
    release = jsonencode({ Version = "2012-10-17", Statement = local.release_statements })
  }
}

resource "aws_iam_role" "github" {
  for_each             = local.github_roles
  name                 = "${local.prefix}-github-${each.key}"
  max_session_duration = 7200
  assume_role_policy = jsonencode({
    Version = "2012-10-17"
    Statement = [{
      Effect    = "Allow"
      Action    = "sts:AssumeRoleWithWebIdentity"
      Principal = { Federated = "arn:aws:iam::${local.account}:oidc-provider/${local.github_issuer}" }
      Condition = { StringEquals = {
        "${local.github_issuer}:aud" = "sts.amazonaws.com"
        "${local.github_issuer}:sub" = "${var.github_subject}:environment:${each.value}"
      } }
    }]
  })
}

resource "aws_iam_role_policy" "github" {
  for_each = local.github_roles
  name     = each.key
  role     = aws_iam_role.github[each.key].id
  policy   = local.github_policies[each.key]
}
