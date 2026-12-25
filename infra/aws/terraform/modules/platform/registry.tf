# One repository per image, in each environment's account. `safe-browsing` and
# `cloudwatch-agent` are copies of public images, so a start doesn't depend on
# other registries, which the isolated subnets can't reach anyway.

resource "aws_ecr_repository" "this" {
  for_each             = toset(concat(local.services, ["cloudwatch-agent"]))
  name                 = "shortas/${var.environment}/${each.key}"
  image_tag_mutability = "IMMUTABLE"
  force_delete         = !var.protected
  image_scanning_configuration {
    scan_on_push = true
  }
}

resource "aws_ecr_lifecycle_policy" "this" {
  for_each   = aws_ecr_repository.this
  repository = each.value.name
  policy = jsonencode({
    rules = [{
      rulePriority = 1
      description  = "Keep the newest images"
      selection    = { tagStatus = "any", countType = "imageCountMoreThan", countNumber = 30 }
      action       = { type = "expire" }
    }]
  })
}
