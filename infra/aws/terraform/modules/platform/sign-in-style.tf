# The look of Cognito's sign-in pages: a plain page with lines instead of a
# card, like the landing page. Colours are those of the dashboard, see
# ui/DESIGN.md. Cognito has no settings for texts, fonts or more lines, so the
# thick line at the top is the form's background image.

locals {
  # The admin panel has no dark theme.
  sign_in_styles = {
    dashboard = { modes = ["LIGHT", "DARK"] }
    admin     = { modes = ["LIGHT"] }
  }
}

# An app without a style has no sign-in page at all.
resource "aws_cognito_managed_login_branding" "app" {
  for_each     = local.sign_in_styles
  user_pool_id = aws_cognito_user_pool.this.id
  client_id    = aws_cognito_user_pool_client.app[each.key].id

  dynamic "asset" {
    for_each = each.value.modes
    content {
      category   = "FORM_LOGO"
      color_mode = asset.value
      extension  = "SVG"
      bytes      = filebase64("${path.module}/sign-in/${each.key}-${lower(asset.value)}.svg")
    }
  }

  dynamic "asset" {
    for_each = each.value.modes
    content {
      category   = "FORM_BACKGROUND"
      color_mode = asset.value
      extension  = "SVG"
      bytes      = filebase64("${path.module}/sign-in/line-${lower(asset.value)}.svg")
    }
  }

  asset {
    category   = "FAVICON_SVG"
    color_mode = "DYNAMIC"
    extension  = "SVG"
    bytes      = filebase64("${path.module}/sign-in/favicon.svg")
  }

  settings = jsonencode({
    categories = {
      form = {
        displayGraphics = false
        location = {
          horizontal = "CENTER"
          vertical   = "CENTER"
        }
      }
      global = {
        colorSchemeMode = each.value.modes == ["LIGHT"] ? "LIGHT" : "DYNAMIC"
        pageFooter = {
          enabled = false
        }
        pageHeader = {
          enabled = false
        }
        spacingDensity = "REGULAR"
      }
    }
    componentClasses = {
      buttons = {
        borderRadius = 3
      }
      divider = {
        darkMode = {
          borderColor = "21293aff"
        }
        lightMode = {
          borderColor = "e2e8f0ff"
        }
      }
      focusState = {
        darkMode = {
          borderColor = "60a5faff"
        }
        lightMode = {
          borderColor = "2563ebff"
        }
      }
      input = {
        borderRadius = 3
        darkMode = {
          defaults = {
            backgroundColor = "0e131dff"
            borderColor     = "313c52ff"
          }
          placeholderColor = "94a3b8ff"
        }
        lightMode = {
          defaults = {
            backgroundColor = "ffffffff"
            borderColor     = "cbd5e1ff"
          }
          placeholderColor = "56657bff"
        }
      }
      inputDescription = {
        darkMode = {
          textColor = "94a3b8ff"
        }
        lightMode = {
          textColor = "56657bff"
        }
      }
      inputLabel = {
        darkMode = {
          textColor = "f1f5f9ff"
        }
        lightMode = {
          textColor = "0f172aff"
        }
      }
      link = {
        darkMode = {
          defaults = {
            textColor = "93c5fdff"
          }
          hover = {
            textColor = "bfdbfeff"
          }
        }
        lightMode = {
          defaults = {
            textColor = "1d4ed8ff"
          }
          hover = {
            textColor = "1e40afff"
          }
        }
      }
      optionControls = {
        darkMode = {
          defaults = {
            backgroundColor = "0e131dff"
            borderColor     = "94a3b8ff"
          }
          selected = {
            backgroundColor = "2563ebff"
            foregroundColor = "ffffffff"
          }
        }
        lightMode = {
          defaults = {
            backgroundColor = "ffffffff"
            borderColor     = "64748bff"
          }
          selected = {
            backgroundColor = "2563ebff"
            foregroundColor = "ffffffff"
          }
        }
      }
      statusIndicator = {
        darkMode = {
          error = {
            backgroundColor = "3a1a22ff"
            borderColor     = "fca5a5ff"
            indicatorColor  = "fca5a5ff"
          }
          pending = {
            indicatorColor = "AAAAAAAA"
          }
          success = {
            backgroundColor = "001a02ff"
            borderColor     = "29ad32ff"
            indicatorColor  = "29ad32ff"
          }
          warning = {
            backgroundColor = "1d1906ff"
            borderColor     = "e0ca57ff"
            indicatorColor  = "e0ca57ff"
          }
        }
        lightMode = {
          error = {
            backgroundColor = "fef2f2ff"
            borderColor     = "b91c1cff"
            indicatorColor  = "b91c1cff"
          }
          pending = {
            indicatorColor = "AAAAAAAA"
          }
          success = {
            backgroundColor = "f2fcf3ff"
            borderColor     = "037f0cff"
            indicatorColor  = "037f0cff"
          }
          warning = {
            backgroundColor = "fffce9ff"
            borderColor     = "8d6605ff"
            indicatorColor  = "8d6605ff"
          }
        }
      }
    }
    components = {
      alert = {
        borderRadius = 0
        lightMode = {
          error = {
            backgroundColor = "fef2f2ff"
            borderColor     = "b91c1cff"
          }
        }
        darkMode = {
          error = {
            backgroundColor = "3a1a22ff"
            borderColor     = "fca5a5ff"
          }
        }
      }
      favicon = {
        enabledTypes = ["SVG"]
      }
      form = {
        backgroundImage = {
          enabled = true
        }
        borderRadius = 0
        darkMode = {
          backgroundColor = "11151fff"
          borderColor     = "11151fff"
        }
        lightMode = {
          backgroundColor = "ffffffff"
          borderColor     = "ffffffff"
        }
        logo = {
          enabled       = true
          formInclusion = "IN"
          location      = "START"
          position      = "TOP"
        }
      }
      pageBackground = {
        image = {
          enabled = false
        }
        lightMode = {
          color = "ffffffff"
        }
        darkMode = {
          color = "11151fff"
        }
      }
      pageText = {
        darkMode = {
          bodyColor        = "cbd5e1ff"
          descriptionColor = "94a3b8ff"
          headingColor     = "f1f5f9ff"
        }
        lightMode = {
          bodyColor        = "334155ff"
          descriptionColor = "56657bff"
          headingColor     = "0f172aff"
        }
      }
      primaryButton = {
        # Dark text: Cognito did not show white text here when it was tried.
        darkMode = {
          defaults = {
            backgroundColor = "60a5faff"
            textColor       = "0f172aff"
          }
          hover = {
            backgroundColor = "93c5fdff"
            textColor       = "0f172aff"
          }
          active = {
            backgroundColor = "3b82f6ff"
            textColor       = "0f172aff"
          }
          disabled = {
            backgroundColor = "1c2232ff"
            borderColor     = "313c52ff"
          }
        }
        lightMode = {
          defaults = {
            backgroundColor = "2563ebff"
            textColor       = "ffffffff"
          }
          hover = {
            backgroundColor = "1d4ed8ff"
            textColor       = "ffffffff"
          }
          active = {
            backgroundColor = "1e40afff"
            textColor       = "ffffffff"
          }
          disabled = {
            backgroundColor = "f1f4f8ff"
            borderColor     = "cbd5e1ff"
          }
        }
      }
      secondaryButton = {
        darkMode = {
          defaults = {
            backgroundColor = "11151fff"
            borderColor     = "313c52ff"
            textColor       = "f1f5f9ff"
          }
          hover = {
            backgroundColor = "1c2232ff"
            borderColor     = "94a3b8ff"
            textColor       = "f1f5f9ff"
          }
          active = {
            backgroundColor = "21293aff"
            borderColor     = "94a3b8ff"
            textColor       = "f1f5f9ff"
          }
        }
        lightMode = {
          defaults = {
            backgroundColor = "ffffffff"
            borderColor     = "cbd5e1ff"
            textColor       = "0f172aff"
          }
          hover = {
            backgroundColor = "f5f7faff"
            borderColor     = "64748bff"
            textColor       = "0f172aff"
          }
          active = {
            backgroundColor = "f1f4f8ff"
            borderColor     = "64748bff"
            textColor       = "0f172aff"
          }
        }
      }
    }
  })
}
