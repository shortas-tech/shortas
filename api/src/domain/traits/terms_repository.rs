//! Accepted versions of the Terms.

use async_trait::async_trait;

use crate::domain::entities::Result;

#[cfg_attr(any(test, feature = "mocks"), mockall::automock)]
#[async_trait]
pub trait TermsRepository: Send + Sync {
    /// The versions the user accepted, in no particular order.
    async fn accepted_versions(&self, user_id: &str) -> Result<Vec<String>>;

    /// Record that the user accepts `version` now. An earlier acceptance of
    /// the same version is kept as it is.
    async fn accept(&self, user_id: &str, version: &str) -> Result<()>;
}
