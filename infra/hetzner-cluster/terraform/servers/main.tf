# Cloud servers paid by the hour, for a rehearsal or for a rebuild while no
# dedicated server can be had. Dedicated ones are ordered by hand in Robot.

terraform {
  required_version = ">= 1.11"
  required_providers {
    hcloud = {
      source  = "hetznercloud/hcloud"
      version = "~> 1.72"
    }
  }
  backend "s3" {
    use_path_style              = true
    skip_credentials_validation = true
    skip_metadata_api_check     = true
    skip_region_validation      = true
    skip_requesting_account_id  = true
    skip_s3_checksum            = true
  }
}

variable "name" {
  description = "As for the platform, such as shortas."
  type        = string
}

variable "location" {
  description = "The same as that of the load balancers."
  type        = string
}

variable "names" {
  description = "Names of the servers. One or three."
  type        = list(string)
  validation {
    condition     = contains([1, 3], length(var.names))
    error_message = "One or three servers, never two: losing either one would stop the cluster."
  }
}

variable "server_type" {
  description = "At least 16 GB of memory and 4 processors, and not Arm (CAX)."
  type        = string
  validation {
    condition     = !startswith(var.server_type, "cax")
    error_message = "Our images don't run on Arm."
  }
}

variable "public_key" {
  description = "Public half of the SSH key for root."
  type        = string
}

provider "hcloud" {}

resource "hcloud_ssh_key" "this" {
  name       = var.name
  public_key = var.public_key
  labels     = { environment = var.name }
}

resource "hcloud_server" "this" {
  for_each    = toset(var.names)
  name        = "${var.name}-${each.key}"
  server_type = var.server_type
  image       = "debian-13"
  location    = var.location
  ssh_keys    = [hcloud_ssh_key.this.id]
  labels      = { environment = var.name }
}

output "servers" {
  value = { for name, server in hcloud_server.this : name => server.ipv4_address }
}
