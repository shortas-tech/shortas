//! DTOs to manage API keys.

use chrono::{DateTime, Utc};
use salvo::oapi::ToSchema;
use serde::{Deserialize, Serialize};

use crate::domain::entities::{ApiKey, NewApiKey, API_KEY_PREFIX};
use crate::domain::traits::ListedApiKey;

/// A key without its secret.
#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ApiKeyDto {
    pub id: String,
    pub name: String,
    /// The start of the key, to recognise it.
    pub prefix: String,
    pub can_write: bool,
    /// Who created it, and as whom it acts.
    pub user_id: String,
    pub creator_email: Option<String>,
    pub creator_name: Option<String>,
    pub created_at: DateTime<Utc>,
    pub expires_at: Option<DateTime<Utc>>,
    /// Exact to a few minutes.
    pub last_used_at: Option<DateTime<Utc>>,
    /// Until when the secret before the last rotation still works.
    pub previous_works_until: Option<DateTime<Utc>>,
}

impl From<ApiKey> for ApiKeyDto {
    fn from(key: ApiKey) -> Self {
        Self {
            prefix: format!("{API_KEY_PREFIX}{}", key.id),
            id: key.id,
            name: key.name,
            can_write: key.can_write,
            user_id: key.user_id,
            creator_email: None,
            creator_name: None,
            created_at: key.created_at,
            expires_at: key.expires_at,
            last_used_at: key.last_used_at,
            previous_works_until: key.previous.map(|(_, until)| until).filter(|until| *until > Utc::now()),
        }
    }
}

impl From<ListedApiKey> for ApiKeyDto {
    fn from(listed: ListedApiKey) -> Self {
        Self { creator_email: listed.creator_email, creator_name: listed.creator_name, ..listed.key.into() }
    }
}

/// The answer to creating and rotating: the only time the key is shown.
#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ApiKeyWithSecretDto {
    /// The full key.
    pub key: String,
    #[serde(flatten)]
    pub details: ApiKeyDto,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CreateApiKeyDto {
    pub name: String,
    /// Read-only unless true.
    #[serde(default)]
    pub can_write: bool,
    /// Without it, the key doesn't expire.
    #[serde(default)]
    pub expires_at: Option<DateTime<Utc>>,
}

impl From<CreateApiKeyDto> for NewApiKey {
    fn from(dto: CreateApiKeyDto) -> Self {
        Self { name: dto.name, can_write: dto.can_write, expires_at: dto.expires_at }
    }
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct RotateApiKeyDto {
    /// Stop the old secret now instead of in 24 hours.
    pub stop_old_now: bool,
}
