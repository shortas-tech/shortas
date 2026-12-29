//! Domain repository trait.

use async_trait::async_trait;
use uuid::Uuid;

use super::route_repository::PaginatedResult;
use crate::domain::entities::{CertificateReport, Result, RouteDomain};

/// Domain repository trait for database operations.
#[cfg_attr(any(test, feature = "mocks"), mockall::automock)]
#[async_trait]
pub trait DomainRepository: Send + Sync {
    /// Get domain by ID.
    async fn get_by_id(&self, id: Uuid) -> Result<Option<RouteDomain>>;

    /// Get domains by multiple IDs.
    async fn get_by_ids(&self, ids: &[Uuid]) -> Result<Vec<RouteDomain>>;

    /// Get domain by name.
    async fn get_by_name(&self, name: &str) -> Result<Option<RouteDomain>>;

    /// List domains for an owner.
    async fn list_by_owner(&self, owner_id: &str) -> Result<Vec<RouteDomain>>;

    /// List shared domains.
    async fn list_shared(&self) -> Result<Vec<RouteDomain>>;

    /// List domains accessible by user (owned + shared), paginated and
    /// optionally name-filtered at the database level.
    async fn list_accessible<'a>(
        &self,
        user_id: &str,
        page: i32,
        page_size: i32,
        search: Option<&'a str>,
    ) -> Result<PaginatedResult<RouteDomain>>;

    /// Count the user's domains that aren't fully verified.
    async fn count_unverified_by_owner(&self, owner_id: &str) -> Result<i64>;

    /// A small sample of the user's not-yet-verified domains (for a
    /// dashboard "needs attention" list). Use `count_unverified_by_owner`
    /// for the true total.
    async fn list_unverified_by_owner(&self, owner_id: &str, limit: i32) -> Result<Vec<RouteDomain>>;

    /// Create a new domain.
    async fn create(&self, domain: &RouteDomain) -> Result<RouteDomain>;

    /// Create a user's own domain, refused with upgrade required when the
    /// owner already has `limit` (`None`: unlimited) non-shared domains.
    async fn create_limited(&self, domain: &RouteDomain, limit: Option<u64>) -> Result<RouteDomain>;

    /// Update an existing domain.
    async fn update(&self, domain: &RouteDomain) -> Result<RouteDomain>;

    /// Delete a domain by ID.
    async fn delete(&self, id: Uuid) -> Result<()>;

    /// Check if domain name exists.
    async fn name_exists(&self, name: &str) -> Result<bool>;

    /// Get domains pending verification.
    async fn get_pending_verification(&self, limit: i32) -> Result<Vec<RouteDomain>>;

    /// Store the result of a check made now, and when the next one is due
    /// (`None` clears it).
    async fn update_verification_status(
        &self,
        id: Uuid,
        status: &str,
        reason: &str,
        next_check: Option<chrono::DateTime<chrono::Utc>>,
    ) -> Result<()>;

    /// Store a report about the certificate of the domain named `name`, if
    /// there is one.
    async fn apply_certificate_report(&self, name: &str, report: CertificateReport) -> Result<()>;
}
