//! Email sending trait.

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use uuid::Uuid;

/// One outbound email. Sending the same message again must hand the provider
/// the same key and the same content, so nothing here may vary per attempt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmailMessage {
    pub to: String,
    pub subject: String,
    pub html_body: String,
    /// Lets a provider that supports it drop repeats of the same email.
    pub idempotency_key: Uuid,
    pub date: DateTime<Utc>,
}

/// Abstraction over how outbound email is actually delivered.
#[cfg_attr(any(test, feature = "mocks"), mockall::automock)]
#[async_trait]
pub trait EmailSender: Send + Sync {
    async fn send(&self, message: &EmailMessage) -> anyhow::Result<()>;
}
