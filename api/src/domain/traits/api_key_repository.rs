//! API key repository trait.

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use uuid::Uuid;

use crate::domain::entities::{ApiKey, Result};

/// A key with who created it, as the directory knows them.
#[derive(Debug, Clone)]
pub struct ListedApiKey {
    pub key: ApiKey,
    pub creator_email: Option<String>,
    pub creator_name: Option<String>,
}

#[cfg_attr(any(test, feature = "mocks"), mockall::automock)]
#[async_trait]
pub trait ApiKeyRepository: Send + Sync {
    /// Stores a key. Forbidden if its creator is not a member (any more), a
    /// conflict if they have `MAX_KEYS` keys there that have not expired.
    async fn create(&self, key: &ApiKey) -> Result<()>;

    async fn get(&self, id: &str) -> Result<Option<ApiKey>>;

    /// A workspace's keys, newest first; with `user_id`, only that person's.
    async fn list<'a>(&self, workspace_id: Uuid, user_id: Option<&'a str>) -> Result<Vec<ListedApiKey>>;

    /// Stores a rotated key's hashes if the stored one still is
    /// `old_hash`; otherwise nothing changes and the answer is false.
    async fn save_rotation(&self, key: &ApiKey, old_hash: &str) -> Result<bool>;

    async fn delete(&self, id: &str) -> Result<()>;

    /// Notes that the key was used, unless that was noted a short time ago.
    async fn touch(&self, id: &str, now: DateTime<Utc>) -> Result<()>;
}
