#!/usr/bin/env bash
# Copies the templates of emails to Object Storage. Needs BUCKET and the
# variables of the AWS command line.
set -euo pipefail

aws s3 sync /app/notification-templates "s3://$BUCKET/notification-templates/" --delete
