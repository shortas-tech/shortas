mock_provider "minio" {}

variables {
  name            = "test"
  location        = "fsn1"
  backup_location = "nbg1"
}

run "promise" {
  command = plan
  assert {
    condition     = minio_s3_bucket_lifecycle.backups.rule[0].noncurrent_version_expiration[0].noncurrent_days + 10 <= 14
    error_message = "With 8 days of use and a day for each clean-up, deleted data would be kept for more than 14 days."
  }
  assert {
    condition     = minio_s3_bucket.backups.object_locking && minio_s3_bucket_versioning.backups.versioning_configuration[0].status == "Enabled"
    error_message = "Deleted files must be kept."
  }
}

run "same_location" {
  command = plan
  variables {
    backup_location = "fsn1"
  }
  expect_failures = [var.backup_location]
}
