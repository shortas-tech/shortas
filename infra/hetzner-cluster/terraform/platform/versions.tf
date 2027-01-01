terraform {
  required_version = ">= 1.11"
  required_providers {
    hcloud = {
      source  = "hetznercloud/hcloud"
      version = "~> 1.72"
    }
    minio = {
      source  = "aminueza/minio"
      version = "~> 3.50"
    }
  }

  # terraform.sh names the bucket: it is in the second location, in the project
  # of the backups, so that the state is there when this location is gone.
  backend "s3" {
    use_path_style              = true
    skip_credentials_validation = true
    skip_metadata_api_check     = true
    skip_region_validation      = true
    skip_requesting_account_id  = true
    skip_s3_checksum            = true
  }
}

# Both providers get their keys from terraform.sh.
provider "hcloud" {}

provider "minio" {
  minio_server        = var.storage_server != "" ? var.storage_server : "${var.location}.your-objectstorage.com"
  minio_region        = var.location
  minio_ssl           = var.storage_server == ""
  skip_bucket_tagging = true
}
