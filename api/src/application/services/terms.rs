//! Whether users accepted the current Terms. Asked on every request, so
//! acceptances are kept in memory.

use std::collections::HashSet;
use std::sync::Arc;

use tokio::sync::RwLock;
use tracing::warn;

use crate::domain::entities::{ApiError, Result};
use crate::domain::traits::TermsRepository;

/// Most users whose acceptance is kept in memory.
const CACHE_MAX: usize = 10_000;

/// What a user is told about the Terms.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TermsStatus {
    /// The current version.
    pub version: String,
    /// The user still has to accept it.
    pub required: bool,
    /// The user accepted another version before.
    pub previously_accepted: bool,
}

pub struct Terms {
    repo: Arc<dyn TermsRepository>,
    /// The current version; `None` asks nobody.
    version: Option<String>,
    /// Users who accepted the current version. That never becomes untrue, so
    /// it doesn't expire. Who has not accepted is not kept: they may do so on
    /// another instance.
    accepted: RwLock<HashSet<String>>,
}

impl Terms {
    pub fn new(repo: Arc<dyn TermsRepository>, version: Option<String>) -> Self {
        Self { repo, version, accepted: RwLock::default() }
    }

    /// The user's status, or `None` when there are no Terms to accept. If the
    /// database can't be read, nothing is required: that must not lock
    /// everyone out.
    pub async fn status(&self, user_id: &str) -> Option<TermsStatus> {
        let version = self.version.clone()?;
        let done = |version| Some(TermsStatus { version, required: false, previously_accepted: false });
        if self.accepted.read().await.contains(user_id) {
            return done(version);
        }
        match self.repo.accepted_versions(user_id).await {
            Ok(versions) if versions.contains(&version) => {
                self.remember(user_id).await;
                done(version)
            }
            Ok(versions) => Some(TermsStatus { version, required: true, previously_accepted: !versions.is_empty() }),
            Err(e) => {
                warn!(user_id, error = %e, "Could not read whether the user accepted the Terms");
                done(version)
            }
        }
    }

    /// Whether the user still has to accept the current Terms.
    pub async fn is_required(&self, user_id: &str) -> bool {
        self.status(user_id).await.is_some_and(|status| status.required)
    }

    /// Accept `version`, which must be the one the user was shown and still
    /// be the current one.
    pub async fn accept(&self, user_id: &str, version: &str) -> Result<()> {
        if self.version.as_deref() != Some(version) {
            return Err(ApiError::conflict("These are not the current Terms. Reload to see the current version."));
        }
        self.repo.accept(user_id, version).await?;
        self.remember(user_id).await;
        Ok(())
    }

    async fn remember(&self, user_id: &str) {
        let mut accepted = self.accepted.write().await;
        if accepted.len() >= CACHE_MAX {
            accepted.clear();
        }
        accepted.insert(user_id.to_string());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::entities::ErrorCode;
    use crate::domain::traits::MockTermsRepository;

    const NOW: &str = "2027-06-01";

    fn terms(repo: MockTermsRepository) -> Terms {
        Terms::new(Arc::new(repo), Some(NOW.into()))
    }

    #[tokio::test]
    async fn an_accepted_version_is_read_once() {
        let mut repo = MockTermsRepository::new();
        repo.expect_accepted_versions().times(1).returning(|_| Ok(vec![NOW.into()]));
        let terms = terms(repo);
        assert!(!terms.is_required("u").await);
        assert!(!terms.is_required("u").await);
    }

    #[tokio::test]
    async fn a_missing_acceptance_is_read_again_each_time() {
        // The user may accept on another instance.
        let mut repo = MockTermsRepository::new();
        let mut reads = 0;
        repo.expect_accepted_versions().times(2).returning(move |_| {
            reads += 1;
            Ok(if reads == 1 { vec![] } else { vec![NOW.into()] })
        });
        let terms = terms(repo);
        assert!(terms.is_required("u").await);
        assert!(!terms.is_required("u").await);
    }

    #[tokio::test]
    async fn an_earlier_version_is_not_enough_but_is_mentioned() {
        let mut repo = MockTermsRepository::new();
        repo.expect_accepted_versions().returning(|_| Ok(vec!["2027-01-15".into()]));
        let status = terms(repo).status("u").await.unwrap();
        assert_eq!(status, TermsStatus { version: NOW.into(), required: true, previously_accepted: true });
    }

    #[tokio::test]
    async fn accepting_counts_at_once() {
        let mut repo = MockTermsRepository::new();
        repo.expect_accept().withf(|user, version| user == "u" && version == NOW).times(1).returning(|_, _| Ok(()));
        repo.expect_accepted_versions().never();
        let terms = terms(repo);
        terms.accept("u", NOW).await.unwrap();
        assert!(!terms.is_required("u").await);
    }

    #[tokio::test]
    async fn only_the_current_version_can_be_accepted() {
        let mut repo = MockTermsRepository::new();
        repo.expect_accept().never();
        assert_eq!(terms(repo).accept("u", "2027-01-15").await.unwrap_err().code, ErrorCode::Conflict);
        let off = Terms::new(Arc::new(MockTermsRepository::new()), None);
        assert_eq!(off.accept("u", NOW).await.unwrap_err().code, ErrorCode::Conflict);
    }

    #[tokio::test]
    async fn a_failing_database_locks_nobody_out_and_is_asked_again() {
        let mut repo = MockTermsRepository::new();
        let mut reads = 0;
        repo.expect_accepted_versions().times(2).returning(move |_| {
            reads += 1;
            if reads == 1 { Err(ApiError::internal("down")) } else { Ok(vec![]) }
        });
        let terms = terms(repo);
        assert!(!terms.is_required("u").await);
        assert!(terms.is_required("u").await);
    }

    #[tokio::test]
    async fn without_a_version_nobody_is_asked() {
        let mut repo = MockTermsRepository::new();
        repo.expect_accepted_versions().never();
        assert_eq!(Terms::new(Arc::new(repo), None).status("u").await, None);
    }
}
