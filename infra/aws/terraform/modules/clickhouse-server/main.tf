# ClickHouse on one EC2 instance. Its data is on a separate volume that
# outlives the instance; old data and backups are in S3.

variable "name" {
  type = string
}

variable "instance_type" {
  type = string
}

variable "volume_gb" {
  type = number
}

variable "zone" {
  type = string
}

variable "subnet_id" {
  type = string
}

variable "security_group_id" {
  type = string
}

variable "password_secret_id" {
  type = string
}

variable "cold_bucket" {
  type = string
}

variable "backup_bucket" {
  type = string
}

variable "clickhouse_version" {
  description = "Pinned: storage and setting defaults change between releases."
  type        = string
  default     = "26.8.65.19"
}

data "aws_region" "current" {}

data "aws_ami" "amazon_linux" {
  most_recent = true
  owners      = ["amazon"]
  filter {
    name   = "name"
    values = ["al2023-ami-2023.*-x86_64"]
  }
}

locals {
  tags    = { Name = var.name }
  scripts = "${path.module}/../../../../../redirect/click-aggregator-api/scripts"
}

resource "aws_ebs_volume" "data" {
  availability_zone = var.zone
  size              = var.volume_gb
  type              = "gp3"
  encrypted         = true
  tags              = local.tags
  lifecycle {
    prevent_destroy = true
  }
}

resource "aws_iam_role" "this" {
  name = var.name
  assume_role_policy = jsonencode({
    Version = "2012-10-17"
    Statement = [{
      Effect    = "Allow"
      Action    = "sts:AssumeRole"
      Principal = { Service = "ec2.amazonaws.com" }
    }]
  })
}

resource "aws_iam_role_policy" "this" {
  name = "access"
  role = aws_iam_role.this.id
  policy = jsonencode({
    Version = "2012-10-17"
    Statement = [
      { Effect = "Allow", Action = ["secretsmanager:GetSecretValue"], Resource = [var.password_secret_id] },
      {
        Effect   = "Allow"
        Action   = ["s3:GetObject", "s3:PutObject", "s3:DeleteObject", "s3:AbortMultipartUpload", "s3:ListMultipartUploadParts"]
        Resource = ["arn:aws:s3:::${var.cold_bucket}/*", "arn:aws:s3:::${var.backup_bucket}/*"]
      },
      { Effect = "Allow", Action = ["s3:ListBucket"], Resource = ["arn:aws:s3:::${var.cold_bucket}", "arn:aws:s3:::${var.backup_bucket}"] },
    ]
  })
}

# Shell access through Session Manager, instead of SSH and its open port, and
# metrics of disk and memory.
resource "aws_iam_role_policy_attachment" "managed" {
  for_each   = toset(["AmazonSSMManagedInstanceCore", "CloudWatchAgentServerPolicy"])
  role       = aws_iam_role.this.name
  policy_arn = "arn:aws:iam::aws:policy/${each.key}"
}

resource "aws_iam_instance_profile" "this" {
  name = var.name
  role = aws_iam_role.this.name
}

resource "aws_instance" "this" {
  ami                         = data.aws_ami.amazon_linux.id
  instance_type               = var.instance_type
  subnet_id                   = var.subnet_id
  vpc_security_group_ids      = [var.security_group_id]
  iam_instance_profile        = aws_iam_instance_profile.this.name
  associate_public_ip_address = false

  user_data_base64 = base64gzip(templatefile("${path.module}/start.sh", {
    volume_id     = aws_ebs_volume.data.id
    version       = var.clickhouse_version
    secret_id     = var.password_secret_id
    region        = data.aws_region.current.region
    cold_bucket   = var.cold_bucket
    backup_bucket = var.backup_bucket
    tuning        = file("${path.module}/tuning.xml")
    name          = var.name
    backup        = file("${local.scripts}/backup_clickhouse.sh")
    restore       = file("${local.scripts}/restore_clickhouse.sh")
  }))
  # The data volume moves to the new instance.
  user_data_replace_on_change = true

  root_block_device {
    volume_size = 30
    volume_type = "gp3"
    encrypted   = true
  }

  metadata_options {
    http_tokens                 = "required"
    http_put_response_hop_limit = 1
  }

  maintenance_options {
    auto_recovery = "default"
  }

  tags = local.tags

  lifecycle {
    ignore_changes = [ami] # a newer image is used when the instance is replaced
  }
}

resource "aws_volume_attachment" "data" {
  device_name                    = "/dev/xvdf"
  volume_id                      = aws_ebs_volume.data.id
  instance_id                    = aws_instance.this.id
  stop_instance_before_detaching = true
}

# Moves the instance to other hardware when AWS finds a fault in its own.
resource "aws_cloudwatch_metric_alarm" "recover" {
  alarm_name          = "${var.name}-recover"
  alarm_description   = "Recovers the instance after a hardware failure"
  namespace           = "AWS/EC2"
  metric_name         = "StatusCheckFailed_System"
  dimensions          = { InstanceId = aws_instance.this.id }
  statistic           = "Maximum"
  period              = 60
  evaluation_periods  = 2
  threshold           = 1
  comparison_operator = "GreaterThanOrEqualToThreshold"
  alarm_actions       = ["arn:aws:automate:${data.aws_region.current.region}:ec2:recover"]
}

output "private_ip" {
  value = aws_instance.this.private_ip
}

output "instance_id" {
  value = aws_instance.this.id
}

output "start_script" {
  value = aws_instance.this.user_data_base64
}
