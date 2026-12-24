# The variables docs/deployment/aws-settings.md lists as required, by service.

locals {
  text     = file("${path.module}/../../../../../../../docs/deployment/aws-settings.md")
  names    = { "Management API" = "api" }
  sections = { for part in slice(split("\n## ", local.text), 1, length(split("\n## ", local.text))) : split("\n", part)[0] => part }
}

output "required" {
  value = { for title, part in local.sections :
    lookup(local.names, title, lower(replace(title, " ", "-"))) => [for match in regexall("(?m)^\\| `([A-Z_0-9]+)` \\|", part) : match[0]]
    if title != "Every service"
  }
}
