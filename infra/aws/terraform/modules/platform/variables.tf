variable "environment" {
  type = string
}

variable "domain" {
  description = "Domain of the environment. The API is at api.<domain>, the dashboard at app.<domain>, the admin panel at admin.<domain>, images at images.<domain>, the guide at docs.<domain>, and the landing page at <domain> and www.<domain>."
  type        = string
}

variable "zone_id" {
  description = "Route 53 hosted zone of the domain."
  type        = string
}

variable "publish_dns" {
  description = "Point the domain's names at this environment. Certificates are validated either way."
  type        = bool
}

variable "shared_domains" {
  description = "Link domains every workspace can use. Point their A records at the `router_addresses` output."
  type        = list(string)
}

variable "zones" {
  description = "Availability zones, at least two."
  type        = list(string)
  validation {
    condition     = length(var.zones) >= 2 && length(var.zones) <= 6
    error_message = "Between two and six zones are needed: the databases require two."
  }
}

variable "front_cidr" {
  type = string
}

variable "backend_cidr" {
  type = string
}

variable "highly_available" {
  description = "Replicas in several zones, one NAT gateway per zone, and long backups."
  type        = bool
}

variable "protected" {
  description = "Refuse to delete stores and load balancers, and anything that still holds data. Turn off, and apply, before destroying the environment."
  type        = bool
  default     = true
}

variable "sizes" {
  description = "What the environment's servers are."
  type = object({
    database_min_capacity = number
    database_max_capacity = number
    cache_node            = string
    broker_instance       = string
    search_instance       = string
    search_volume_gb      = number
    clickhouse_instance   = string
    clickhouse_volume_gb  = number
  })
}

variable "kinesis_shards" {
  description = "Shards of each stream. Null for on-demand capacity."
  type        = number
  default     = null
}

variable "waf_blocks" {
  description = "Block what the managed firewall rules match. Off, matches are only counted. The rate limit always blocks."
  type        = bool
  default     = false
}

variable "billing_enabled" {
  description = "Paid plans through Polar. Fill in the `polar` secret before turning it on."
  type        = bool
  default     = false
}

variable "github_subject" {
  description = "How GitHub names the repository that may release here: `sub_claim_prefix` of `gh api repos/<owner>/<repository>/actions/oidc/customization/sub`. Empty for none."
  type        = string
  default     = ""
}

variable "allow_exec" {
  description = "Allow opening a shell in tasks, for checks in dev."
  type        = bool
  default     = false
}

variable "email_from" {
  description = "Sender of emails. Its domain is verified in SES by this module when it is the environment's domain."
  type        = string
}

variable "sales_email" {
  type    = string
  default = ""
}

variable "policies_published" {
  description = "The landing site has the Terms and policies: the dashboard and the guide link to them."
  type        = bool
  default     = false
}

variable "terms_version" {
  description = "Version of the Terms users must accept: the date in ui/landing/legal/terms.md. Empty asks nobody."
  type        = string
  default     = ""
  validation {
    condition     = var.terms_version == "" || can(regex("^\\d{4}-\\d{2}-\\d{2}$", var.terms_version))
    error_message = "Must be empty or a date such as 2027-01-15."
  }
  validation {
    condition     = var.terms_version == "" || var.policies_published
    error_message = "Publish the policies first, and set policies_published."
  }
}

variable "ga_measurement_id" {
  description = "Google Analytics on the landing site, after visitors accept it. Empty for none."
  type        = string
  default     = ""
  validation {
    condition     = var.ga_measurement_id == "" || can(regex("^G-[A-Z0-9]+$", var.ga_measurement_id))
    error_message = "Must be empty or a measurement ID such as G-XXXXXXXXXX."
  }
  validation {
    condition     = var.ga_measurement_id == "" || var.policies_published
    error_message = "The banner links to the cookie policy: publish the policies first, and set policies_published."
  }
}

variable "log_retention_days" {
  type = number
}

variable "test_link" {
  description = "A link of ours that is checked from outside, such as https://links.example.com/check. Create it in the dashboard first. Empty for none."
  type        = string
  default     = ""
  validation {
    condition     = var.test_link == "" || can(regex("^https://[^/]+/.+$", var.test_link))
    error_message = "Must be empty or a whole address: https://<domain>/<link>."
  }
}
