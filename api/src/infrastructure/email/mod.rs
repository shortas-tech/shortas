//! Email sending abstraction. SMTP (a provider, or MailHog in dev) or AWS SES.

pub mod sender;
pub mod ses_sender;
pub mod smtp_sender;

pub use sender::*;
pub use ses_sender::*;
pub use smtp_sender::*;

use std::sync::Arc;

use crate::settings::EmailSettings;

/// Build the configured email sender ("smtp" or "ses"). Any other provider is
/// an error, so that a typo doesn't silently send through SES.
pub async fn build_email_sender(settings: &EmailSettings) -> anyhow::Result<Arc<dyn EmailSender>> {
    match settings.provider.as_str() {
        "smtp" => Ok(Arc::new(SmtpEmailSender::new(settings)?)),
        "ses" => Ok(Arc::new(SesEmailSender::new(settings).await?)),
        other => anyhow::bail!("unsupported email.provider '{other}': use \"smtp\" or \"ses\""),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn build(provider: &str) -> anyhow::Result<Arc<dyn EmailSender>> {
        build_email_sender(&EmailSettings {
            provider: provider.to_string(),
            ..EmailSettings::default()
        })
        .await
    }

    #[tokio::test]
    async fn builds_the_supported_providers() {
        assert!(build("smtp").await.is_ok());
        assert!(build("ses").await.is_ok());
    }

    #[tokio::test]
    async fn rejects_any_other_provider() {
        for provider in ["resend", "", "SMTP"] {
            let error = build(provider).await.err().unwrap().to_string();
            assert!(error.contains(&format!("'{provider}'")), "{error}");
            assert!(error.contains("smtp") && error.contains("ses"), "{error}");
        }
    }

    #[test]
    fn an_unset_provider_means_ses() {
        let settings: EmailSettings = serde_json::from_str("{}").unwrap();
        assert_eq!(settings.provider, "ses");
        assert_eq!(EmailSettings::default().provider, "ses");
    }
}
