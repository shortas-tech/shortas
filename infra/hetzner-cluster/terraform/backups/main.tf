# The bucket for backups: in another location than the servers, and in a Hetzner
# project of its own, because a key of Object Storage opens its whole project.

terraform {
  required_version = ">= 1.11"
  required_providers {
    minio = {
      source  = "aminueza/minio"
      version = "~> 3.50"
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
  description = "Where the servers are."
  type        = string
}

variable "backup_location" {
  description = "Another location than that of the servers."
  type        = string
  validation {
    condition     = contains(["fsn1", "nbg1", "hel1"], var.backup_location) && var.backup_location != var.location
    error_message = "It must be fsn1, nbg1 or hel1, and another one than that of the servers."
  }
}

variable "protected" {
  description = "Refuse to delete the bucket, and keep each file for 7 days whatever happens."
  type        = bool
  default     = true
}

variable "storage_server" {
  description = "Another storage than Hetzner's, as host:port, for trying this out."
  type        = string
  default     = ""
}

provider "minio" {
  minio_server        = var.storage_server != "" ? var.storage_server : "${var.backup_location}.your-objectstorage.com"
  minio_region        = var.backup_location
  minio_ssl           = var.storage_server == ""
  skip_bucket_tagging = true
}

resource "minio_s3_bucket" "backups" {
  bucket         = "${var.name}-backups"
  acl            = "private"
  object_locking = var.protected
  # Otherwise only an empty bucket can be deleted.
  force_destroy = !var.protected
}

resource "minio_s3_bucket_versioning" "backups" {
  bucket = minio_s3_bucket.backups.bucket
  versioning_configuration {
    status = "Enabled"
  }
}

# The servers hold a key that could delete everything here. For its first 7 days
# no key can delete a file for good, not even the owner's.
resource "minio_s3_bucket_object_lock_configuration" "backups" {
  count  = var.protected ? 1 : 0
  bucket = minio_s3_bucket_versioning.backups.bucket
  rule {
    default_retention {
      mode = "COMPLIANCE"
      days = 7
    }
  }
}

# The privacy policy promises that deleted data is gone from backups after 14
# days. A full copy is needed for up to 8 days, to restore any moment of the last
# 7. Then come 4 days here, and a day until each of the two clean-ups runs.
resource "minio_s3_bucket_lifecycle" "backups" {
  bucket = minio_s3_bucket_versioning.backups.bucket
  rule {
    id = "deleted-files"
    expiration {
      expired_object_delete_marker = true
    }
    noncurrent_version_expiration {
      noncurrent_days = 4
    }
    abort_incomplete_multipart_upload {
      days_after_initiation = 1
    }
  }
}

resource "terraform_data" "protected" {
  count            = var.protected ? 1 : 0
  triggers_replace = minio_s3_bucket.backups.id
  lifecycle {
    prevent_destroy = true
  }
}

output "bucket" {
  value = minio_s3_bucket.backups.bucket
}
