# Cognito: users of the dashboard and administrators.

variable "require_mfa" {
  type    = bool
  default = false
}

variable "threat_protection" {
  description = "Cognito's protection against stolen passwords. Billed per user."
  type        = bool
  default     = false
}

locals {
  cognito_issuer = "https://cognito-idp.${local.region}.amazonaws.com/${aws_cognito_user_pool.this.id}"
  cognito_login  = "https://${aws_cognito_user_pool_domain.this.domain}.auth.${local.region}.amazoncognito.com"

  # Where each app is, and the path it returns to after signing out.
  sign_in_apps = {
    dashboard = { url = "https://app.${var.domain}", signed_out = "/logged-out" }
    admin     = { url = "https://admin.${var.domain}", signed_out = "/" }
  }
}

resource "aws_cognito_user_pool" "this" {
  name                     = local.prefix
  username_attributes      = ["email"]
  auto_verified_attributes = ["email"]
  mfa_configuration        = var.require_mfa ? "ON" : "OPTIONAL"
  user_pool_tier           = var.threat_protection ? "PLUS" : "ESSENTIALS"
  deletion_protection      = var.highly_available ? "ACTIVE" : "INACTIVE"

  password_policy {
    minimum_length                   = 12
    require_lowercase                = true
    require_uppercase                = true
    require_numbers                  = true
    require_symbols                  = var.highly_available
    temporary_password_validity_days = 7
  }

  software_token_mfa_configuration {
    enabled = true
  }

  account_recovery_setting {
    recovery_mechanism {
      name     = "verified_email"
      priority = 1
    }
  }

  user_pool_add_ons {
    advanced_security_mode = var.threat_protection ? "ENFORCED" : "OFF"
  }

  verification_message_template {
    default_email_option = "CONFIRM_WITH_CODE"
    email_subject        = "Your Shortas verification code"
    email_message        = "Your verification code is {####}"
  }
}

resource "aws_cognito_user_pool_domain" "this" {
  domain       = "${local.prefix}-${local.account}"
  user_pool_id = aws_cognito_user_pool.this.id
}

# One client per app, so that administrator sessions are apart. Who is an
# administrator is decided by the group below.
resource "aws_cognito_user_pool_client" "app" {
  for_each     = local.sign_in_apps
  name         = "${local.prefix}-${each.key}"
  user_pool_id = aws_cognito_user_pool.this.id

  allowed_oauth_flows_user_pool_client = true
  allowed_oauth_flows                  = ["code"]
  allowed_oauth_scopes                 = ["email", "openid", "profile"]
  supported_identity_providers         = ["COGNITO"]
  callback_urls                        = ["${each.value.url}/callback"]
  logout_urls                          = ["${each.value.url}${each.value.signed_out}"]
  explicit_auth_flows                  = ["ALLOW_REFRESH_TOKEN_AUTH", "ALLOW_USER_SRP_AUTH"]

  generate_secret               = false # runs in browsers
  prevent_user_existence_errors = "ENABLED"
  enable_token_revocation       = true
  read_attributes               = ["email", "email_verified", "name"]
  write_attributes              = ["email", "name"]

  access_token_validity  = 1
  id_token_validity      = 1
  refresh_token_validity = 7
  token_validity_units {
    access_token  = "hours"
    id_token      = "hours"
    refresh_token = "days"
  }
}

resource "aws_cognito_user_group" "admin" {
  name         = "admin"
  user_pool_id = aws_cognito_user_pool.this.id
}
