use std::sync::Arc;

use anyhow::Result;

use crate::model::Keycert;

#[async_trait::async_trait()]
pub trait CryptoStore {
    async fn get_certificate(&self, server_name: &str) -> Result<Option<Keycert>>;
}

#[async_trait::async_trait()]
pub trait CryptoCache {
    async fn get_certificate(&self, server_name: &str) -> Result<Option<Arc<Keycert>>>;

    async fn invalidate(&self, server_name: &str) -> Result<()>;
    /// Forgets everything, after changes may have been missed.
    async fn clear(&self);
}
