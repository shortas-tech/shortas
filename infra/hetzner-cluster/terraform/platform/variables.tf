variable "name" {
  description = "Goes in front of every name, such as shortas. Names of buckets are shared by all of Hetzner's customers."
  type        = string
}

variable "location" {
  description = "Where the servers are. Load balancers reach them only within eu-central."
  type        = string
  validation {
    condition     = contains(["fsn1", "nbg1", "hel1"], var.location)
    error_message = "It must be fsn1, nbg1 or hel1."
  }
}

variable "servers" {
  description = "Names of the servers in the cluster and their public IPv4 addresses. One or three."
  type        = map(string)
  validation {
    condition     = length(var.servers) != 2
    error_message = "Never two servers: losing either one would stop the cluster. Add both new ones together."
  }
  validation {
    condition     = alltrue([for address in values(var.servers) : can(cidrnetmask("${address}/32"))])
    error_message = "Every server needs an IPv4 address."
  }
}

variable "load_balancer_type" {
  description = "lb11 takes 10,000 connections at a time, lb21 20,000, lb31 40,000. Changing it keeps the addresses."
  type        = string
  default     = "lb11"
}

variable "domain" {
  description = "The landing page is at this name. app., api., auth., docs., admin., images. and www. are in front of it."
  type        = string
}

variable "short_link_names" {
  description = "Full names that lead to the short links: shared domains, and the one customers point a CNAME at."
  type        = list(string)
}

variable "dns_zone" {
  description = "Domain whose DNS Hetzner serves, created here. Empty: enter the output dns_records at your DNS provider."
  type        = string
  default     = ""
  validation {
    condition = var.dns_zone == "" || alltrue([
      for name in concat([var.domain], var.short_link_names) : name == var.dns_zone || endswith(name, ".${var.dns_zone}")
    ])
    error_message = "The domain and all names of short links must be in this zone."
  }
}

variable "protected" {
  description = "Refuse to delete or replace load balancers, buckets and DNS. Turn it off only for an environment that will be deleted."
  type        = bool
  default     = true
}

variable "storage_server" {
  description = "Another storage than Hetzner's, as host:port, for trying this out."
  type        = string
  default     = ""
}
