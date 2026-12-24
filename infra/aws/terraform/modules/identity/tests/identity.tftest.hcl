mock_provider "aws" {}

variables {
  environment        = "test"
  vpc_id             = "vpc-1"
  allow_exec         = false
  log_retention_days = 1
  policy             = [{ Effect = "Allow", Action = ["s3:GetObject"], Resource = ["arn:aws:s3:::a/*"] }]
}

run "first" {
  variables {
    name        = "first"
    secret_arns = ["arn:aws:secretsmanager:us-east-1:1:secret:first"]
  }
}

run "second" {
  variables {
    name        = "second"
    secret_arns = ["arn:aws:secretsmanager:us-east-1:1:secret:second"]
  }
  assert {
    condition = (
      aws_iam_role.task.name != "shortas-test-first" && aws_iam_role.start.name != "shortas-test-first-start" &&
      aws_security_group.this.name != "shortas-test-first" && aws_cloudwatch_log_group.this.name != run.first.log_group &&
      !strcontains(aws_iam_role_policy.start.policy, "secret:first") && strcontains(aws_iam_role_policy.start.policy, "secret:second")
    )
    error_message = "Two services share a role, security group, log group or secret."
  }
}
