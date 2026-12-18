//! Which users a system admin blocked, cached briefly so the auth middleware
//! does not read the database on every request.
//!
//! A block takes effect within the cache's lifetime on every instance, and at
//! once on the instance that handled it (`forget`).

use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use tokio::sync::RwLock;
use tracing::warn;

use crate::domain::traits::UserRepository;

/// How long a user's blocked state is trusted before it is read again.
pub const BLOCKED_USERS_TTL: Duration = Duration::from_secs(30);

pub struct BlockedUsers {
    users: Arc<dyn UserRepository>,
    ttl: Duration,
    cache: RwLock<HashMap<String, (bool, Instant)>>,
}

impl BlockedUsers {
    pub fn new(users: Arc<dyn UserRepository>) -> Self {
        Self::with_ttl(users, BLOCKED_USERS_TTL)
    }

    pub fn with_ttl(users: Arc<dyn UserRepository>, ttl: Duration) -> Self {
        Self { users, ttl, cache: RwLock::new(HashMap::new()) }
    }

    /// Whether `user_id` is blocked. If the database cannot be read, the last
    /// known state is used, or not blocked: an outage of the lookup must not
    /// lock every user out.
    pub async fn is_blocked(&self, user_id: &str) -> bool {
        let cached = self.cache.read().await.get(user_id).copied();
        if let Some((blocked, at)) = cached {
            if at.elapsed() < self.ttl {
                return blocked;
            }
        }
        match self.users.is_blocked(user_id).await {
            Ok(blocked) => {
                let mut cache = self.cache.write().await;
                // Bounded by the users active within one TTL; drop the stale.
                if cache.len() > 10_000 {
                    let ttl = self.ttl;
                    cache.retain(|_, (_, at)| at.elapsed() < ttl);
                }
                cache.insert(user_id.to_string(), (blocked, Instant::now()));
                blocked
            }
            Err(e) => {
                warn!(user_id, error = %e, "Could not read whether the user is blocked");
                cached.map(|(blocked, _)| blocked).unwrap_or(false)
            }
        }
    }

    /// Forget `user_id`'s state after a block or unblock, so this instance
    /// applies it at once.
    pub async fn forget(&self, user_id: &str) {
        self.cache.write().await.remove(user_id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::entities::ApiError;
    use crate::domain::traits::MockUserRepository;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

    fn repo(blocked: Arc<AtomicBool>, reads: Arc<AtomicUsize>) -> Arc<dyn UserRepository> {
        let mut repo = MockUserRepository::new();
        repo.expect_is_blocked().returning(move |_| {
            reads.fetch_add(1, Ordering::SeqCst);
            Ok(blocked.load(Ordering::SeqCst))
        });
        Arc::new(repo)
    }

    #[tokio::test]
    async fn caches_for_the_ttl_and_forget_reads_again() {
        let (blocked, reads) = (Arc::new(AtomicBool::new(false)), Arc::new(AtomicUsize::new(0)));
        let users = BlockedUsers::new(repo(blocked.clone(), reads.clone()));
        assert!(!users.is_blocked("u").await);
        blocked.store(true, Ordering::SeqCst);
        assert!(!users.is_blocked("u").await, "cached");
        assert_eq!(reads.load(Ordering::SeqCst), 1);
        users.forget("u").await;
        assert!(users.is_blocked("u").await, "read again after forget");
    }

    #[tokio::test]
    async fn expires_after_the_ttl() {
        let (blocked, reads) = (Arc::new(AtomicBool::new(false)), Arc::new(AtomicUsize::new(0)));
        let users = BlockedUsers::with_ttl(repo(blocked.clone(), reads.clone()), Duration::ZERO);
        assert!(!users.is_blocked("u").await);
        blocked.store(true, Ordering::SeqCst);
        assert!(users.is_blocked("u").await);
        assert_eq!(reads.load(Ordering::SeqCst), 2);
    }

    #[tokio::test]
    async fn a_failed_read_keeps_the_last_state_or_lets_the_user_in() {
        let mut repo = MockUserRepository::new();
        let calls = Arc::new(AtomicUsize::new(0));
        let n = calls.clone();
        repo.expect_is_blocked().returning(move |_| {
            if n.fetch_add(1, Ordering::SeqCst) == 0 { Ok(true) } else { Err(ApiError::internal("down")) }
        });
        let users = BlockedUsers::with_ttl(Arc::new(repo), Duration::ZERO);
        assert!(users.is_blocked("u").await);
        assert!(users.is_blocked("u").await, "last known state");
        assert!(!users.is_blocked("someone-else").await, "unknown: not blocked");
    }
}
