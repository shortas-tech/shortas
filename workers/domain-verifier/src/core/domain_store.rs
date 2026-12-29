use anyhow::Result;
use chrono::{DateTime, Utc};
use dyn_clone::{clone_trait_object, DynClone};

use crate::model::Domain;

#[async_trait::async_trait()]
pub trait DomainStore: DynClone {
    async fn store_domain(&self, domain: &Domain) -> Result<()>;
    async fn update_domain(&self, domain: &Domain) -> Result<()>;
    async fn delete_domain(&self, id: &str) -> Result<()>;
    async fn get_domain(&self, id: &str) -> Result<Option<Domain>>;
    async fn get_domain_by_name(&self, name: &str, owner_id: &str) -> Result<Option<Domain>>;
    async fn list_domains(
        &self,
        owner_id: Option<&str>,
        page: u32,
        page_size: u32,
    ) -> Result<(Vec<Domain>, u64)>;
    async fn get_domains_for_verification(
        &self,
        before: DateTime<Utc>,
        limit: usize,
    ) -> Result<Vec<Domain>>;

    /// Takes a domain that is due at `now`, by moving its next check to
    /// `until`. Returns it as it is then, or `None` if it isn't due (anymore):
    /// of several copies that try, one gets it.
    async fn take_for_check(&self, id: &str, now: DateTime<Utc>, until: DateTime<Utc>) -> Result<Option<Domain>>;

    /// Stores a check's result if the domain's next check is still `taken_until`.
    /// Otherwise it was changed, checked or removed in the meantime: the
    /// result is outdated, and this returns `false`.
    async fn finish_check(&self, checked: &Domain, taken_until: Option<DateTime<Utc>>) -> Result<bool>;
}

clone_trait_object!(DomainStore);

/// How long a copy of the service has for one check. After that, the domain is
/// due again, in case the copy was killed.
pub const CHECK_LIMIT: chrono::Duration = chrono::Duration::minutes(10);

/// What [`register_domain`] did.
#[derive(Debug, Clone)]
pub enum Registration {
    /// No domain with this name and owner was known.
    Created(Domain),
    /// The same domain was registered again: its challenge value and shared
    /// flag were updated, its status kept, and a check scheduled now.
    Refreshed(Domain),
    /// A different domain with this name and owner was known (left over from
    /// an earlier removal) and has been replaced by this one.
    Replaced(Domain),
}

/// Register `domain` for verification. A known domain with the same name and
/// owner never blocks registration: the same ID is refreshed, a different ID
/// replaced, so a re-added domain is always checked under its new identity.
pub async fn register_domain<S>(store: &S, domain: Domain) -> Result<Registration>
where
    S: DomainStore + Sync + ?Sized,
{
    match store.get_domain_by_name(&domain.name, &domain.owner_id).await? {
        None => {
            store.store_domain(&domain).await?;
            Ok(Registration::Created(domain))
        }
        Some(existing) if existing.id == domain.id => {
            let refreshed = Domain {
                txt_challenge_value: domain.txt_challenge_value,
                skip_dns_checks: domain.skip_dns_checks,
                next_check_at: Some(Utc::now()),
                ..existing
            };
            store.update_domain(&refreshed).await?;
            Ok(Registration::Refreshed(refreshed))
        }
        Some(existing) => {
            store.delete_domain(&existing.id).await?;
            store.store_domain(&domain).await?;
            Ok(Registration::Replaced(domain))
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::model::{VerificationReason, VerificationStatus};
    use std::collections::HashMap;
    use std::sync::Mutex;

    /// In-memory mock implementation of DomainStore for testing.
    #[derive(Clone, Default)]
    pub(crate) struct InMemoryDomainStore {
        pub(crate) domains: std::sync::Arc<Mutex<HashMap<String, Domain>>>,
    }

    #[async_trait::async_trait()]
    impl DomainStore for InMemoryDomainStore {
        async fn store_domain(&self, domain: &Domain) -> Result<()> {
            let mut map = self.domains.lock().unwrap();
            if map.contains_key(&domain.id) {
                anyhow::bail!("already exists");
            }
            map.insert(domain.id.clone(), domain.clone());
            Ok(())
        }

        async fn update_domain(&self, domain: &Domain) -> Result<()> {
            let mut map = self.domains.lock().unwrap();
            if !map.contains_key(&domain.id) {
                anyhow::bail!("not found");
            }
            map.insert(domain.id.clone(), domain.clone());
            Ok(())
        }

        async fn delete_domain(&self, id: &str) -> Result<()> {
            let mut map = self.domains.lock().unwrap();
            map.remove(id);
            Ok(())
        }

        async fn get_domain(&self, id: &str) -> Result<Option<Domain>> {
            let map = self.domains.lock().unwrap();
            Ok(map.get(id).cloned())
        }

        async fn get_domain_by_name(&self, name: &str, owner_id: &str) -> Result<Option<Domain>> {
            let map = self.domains.lock().unwrap();
            Ok(map
                .values()
                .find(|d| d.name == name && d.owner_id == owner_id)
                .cloned())
        }

        async fn list_domains(
            &self,
            owner_id: Option<&str>,
            page: u32,
            page_size: u32,
        ) -> Result<(Vec<Domain>, u64)> {
            let map = self.domains.lock().unwrap();
            let mut domains: Vec<Domain> = match owner_id {
                Some(oid) => map.values().filter(|d| d.owner_id == oid).cloned().collect(),
                None => map.values().cloned().collect(),
            };
            domains.sort_by(|a, b| a.name.cmp(&b.name));
            let total = domains.len() as u64;
            let skip = ((page - 1) * page_size) as usize;
            let page_domains = domains.into_iter().skip(skip).take(page_size as usize).collect();
            Ok((page_domains, total))
        }

        async fn get_domains_for_verification(
            &self,
            before: DateTime<Utc>,
            limit: usize,
        ) -> Result<Vec<Domain>> {
            let map = self.domains.lock().unwrap();
            let mut domains: Vec<Domain> = map
                .values()
                .filter(|d| match d.next_check_at {
                    Some(t) => t <= before,
                    None => true,
                })
                .cloned()
                .collect();
            domains.truncate(limit);
            Ok(domains)
        }

        async fn take_for_check(&self, id: &str, now: DateTime<Utc>, until: DateTime<Utc>) -> Result<Option<Domain>> {
            let mut map = self.domains.lock().unwrap();
            let due = map.get_mut(id).filter(|d| d.next_check_at.is_none_or(|t| t <= now));
            Ok(due.map(|d| {
                d.next_check_at = Some(until);
                d.clone()
            }))
        }

        async fn finish_check(&self, checked: &Domain, taken_until: Option<DateTime<Utc>>) -> Result<bool> {
            let mut map = self.domains.lock().unwrap();
            let taken = map.get_mut(&checked.id).filter(|d| d.next_check_at == taken_until);
            Ok(taken.map(|d| *d = checked.clone()).is_some())
        }
    }

    #[tokio::test]
    async fn test_store_keeps_challenge_value_and_skip_flag() {
        let store = InMemoryDomainStore::default();
        let domain = Domain {
            txt_challenge_value: Some("shortas-verify=0123456789abcdef0123456789abcdef".into()),
            skip_dns_checks: true,
            ..Domain::new("d1".into(), "example.com".into(), "o1".into())
        };

        store.store_domain(&domain).await.unwrap();

        let retrieved = store.get_domain("d1").await.unwrap().unwrap();
        assert_eq!(retrieved.txt_challenge_value, domain.txt_challenge_value);
        assert!(retrieved.skip_dns_checks);
    }

    #[tokio::test]
    async fn test_store_and_get_domain() {
        let store = InMemoryDomainStore::default();
        let domain = Domain::new("d1".into(), "example.com".into(), "o1".into());

        store.store_domain(&domain).await.unwrap();

        let retrieved = store.get_domain("d1").await.unwrap();
        assert!(retrieved.is_some());
        let retrieved = retrieved.unwrap();
        assert_eq!(retrieved.id, "d1");
        assert_eq!(retrieved.name, "example.com");
    }

    #[tokio::test]
    async fn test_get_nonexistent_domain_returns_none() {
        let store = InMemoryDomainStore::default();
        let result = store.get_domain("nonexistent").await.unwrap();
        assert!(result.is_none());
    }

    #[tokio::test]
    async fn test_store_duplicate_fails() {
        let store = InMemoryDomainStore::default();
        let domain = Domain::new("d1".into(), "example.com".into(), "o1".into());

        store.store_domain(&domain).await.unwrap();
        let result = store.store_domain(&domain).await;
        assert!(result.is_err());
    }

    #[tokio::test]
    async fn test_update_domain() {
        let store = InMemoryDomainStore::default();
        let mut domain = Domain::new("d1".into(), "example.com".into(), "o1".into());
        store.store_domain(&domain).await.unwrap();

        domain.status = VerificationStatus::Verified;
        domain.verification_reason = VerificationReason::TxtRecordValid;
        store.update_domain(&domain).await.unwrap();

        let updated = store.get_domain("d1").await.unwrap().unwrap();
        assert_eq!(updated.status, VerificationStatus::Verified);
        assert_eq!(updated.verification_reason, VerificationReason::TxtRecordValid);
    }

    #[tokio::test]
    async fn test_update_nonexistent_fails() {
        let store = InMemoryDomainStore::default();
        let domain = Domain::new("d1".into(), "example.com".into(), "o1".into());
        let result = store.update_domain(&domain).await;
        assert!(result.is_err());
    }

    #[tokio::test]
    async fn test_delete_domain() {
        let store = InMemoryDomainStore::default();
        let domain = Domain::new("d1".into(), "example.com".into(), "o1".into());
        store.store_domain(&domain).await.unwrap();

        store.delete_domain("d1").await.unwrap();

        let result = store.get_domain("d1").await.unwrap();
        assert!(result.is_none());
    }

    #[tokio::test]
    async fn test_get_domain_by_name() {
        let store = InMemoryDomainStore::default();
        let domain = Domain::new("d1".into(), "example.com".into(), "o1".into());
        store.store_domain(&domain).await.unwrap();

        let found = store.get_domain_by_name("example.com", "o1").await.unwrap();
        assert!(found.is_some());
        assert_eq!(found.unwrap().id, "d1");

        // Different owner
        let not_found = store.get_domain_by_name("example.com", "other").await.unwrap();
        assert!(not_found.is_none());
    }

    #[tokio::test]
    async fn test_list_domains_all() {
        let store = InMemoryDomainStore::default();
        store.store_domain(&Domain::new("d1".into(), "aaa.com".into(), "o1".into())).await.unwrap();
        store.store_domain(&Domain::new("d2".into(), "bbb.com".into(), "o1".into())).await.unwrap();
        store.store_domain(&Domain::new("d3".into(), "ccc.com".into(), "o2".into())).await.unwrap();

        let (domains, total) = store.list_domains(None, 1, 10).await.unwrap();
        assert_eq!(total, 3);
        assert_eq!(domains.len(), 3);
    }

    #[tokio::test]
    async fn test_list_domains_by_owner() {
        let store = InMemoryDomainStore::default();
        store.store_domain(&Domain::new("d1".into(), "aaa.com".into(), "o1".into())).await.unwrap();
        store.store_domain(&Domain::new("d2".into(), "bbb.com".into(), "o2".into())).await.unwrap();

        let (domains, total) = store.list_domains(Some("o1"), 1, 10).await.unwrap();
        assert_eq!(total, 1);
        assert_eq!(domains[0].owner_id, "o1");
    }

    #[tokio::test]
    async fn test_list_domains_pagination() {
        let store = InMemoryDomainStore::default();
        for i in 0..5 {
            store
                .store_domain(&Domain::new(
                    format!("d{}", i),
                    format!("{:03}.com", i),
                    "o1".into(),
                ))
                .await
                .unwrap();
        }

        let (page1, total) = store.list_domains(None, 1, 2).await.unwrap();
        assert_eq!(total, 5);
        assert_eq!(page1.len(), 2);

        let (page2, _) = store.list_domains(None, 2, 2).await.unwrap();
        assert_eq!(page2.len(), 2);

        let (page3, _) = store.list_domains(None, 3, 2).await.unwrap();
        assert_eq!(page3.len(), 1);
    }

    #[tokio::test]
    async fn test_get_domains_for_verification() {
        let store = InMemoryDomainStore::default();
        let now = Utc::now();

        // Domain due for verification (next_check_at in the past)
        let mut d1 = Domain::new("d1".into(), "due.com".into(), "o1".into());
        d1.next_check_at = Some(now - chrono::Duration::minutes(5));
        store.store_domain(&d1).await.unwrap();

        // Domain not yet due (next_check_at in the future)
        let mut d2 = Domain::new("d2".into(), "notdue.com".into(), "o1".into());
        d2.next_check_at = Some(now + chrono::Duration::minutes(30));
        store.store_domain(&d2).await.unwrap();

        // Domain with no next_check_at (should be included)
        let mut d3 = Domain::new("d3".into(), "nonext.com".into(), "o1".into());
        d3.next_check_at = None;
        store.store_domain(&d3).await.unwrap();

        let due = store.get_domains_for_verification(now, 100).await.unwrap();
        let due_ids: Vec<&str> = due.iter().map(|d| d.id.as_str()).collect();

        assert!(due_ids.contains(&"d1"));
        assert!(!due_ids.contains(&"d2"));
        assert!(due_ids.contains(&"d3"));
    }

    #[tokio::test]
    async fn test_get_domains_for_verification_respects_limit() {
        let store = InMemoryDomainStore::default();
        let now = Utc::now();

        for i in 0..10 {
            let mut d = Domain::new(format!("d{}", i), format!("{}.com", i), "o1".into());
            d.next_check_at = Some(now - chrono::Duration::minutes(1));
            store.store_domain(&d).await.unwrap();
        }

        let due = store.get_domains_for_verification(now, 3).await.unwrap();
        assert_eq!(due.len(), 3);
    }

    #[test]
    fn test_domain_store_clone() {
        let store = InMemoryDomainStore::default();
        let boxed: Box<dyn DomainStore> = Box::new(store);
        let _cloned = boxed.clone();
    }

    // ---- register_domain ----

    fn registration(id: &str, value: Option<&str>, skip: bool) -> Domain {
        Domain {
            txt_challenge_value: value.map(String::from),
            skip_dns_checks: skip,
            ..Domain::new(id.into(), "go.example.com".into(), "o1".into())
        }
    }

    #[tokio::test]
    async fn register_new_domain_creates_it() {
        let store = InMemoryDomainStore::default();
        let result = register_domain(&store, registration("d1", Some("v1"), false)).await.unwrap();
        assert!(matches!(result, Registration::Created(_)));
        assert_eq!(store.get_domain("d1").await.unwrap().unwrap().txt_challenge_value.as_deref(), Some("v1"));
    }

    #[tokio::test]
    async fn register_same_id_refreshes_value_and_flag_and_keeps_status() {
        let store = InMemoryDomainStore::default();
        let mut existing = registration("d1", None, false);
        existing.status = VerificationStatus::Verified;
        existing.verification_reason = VerificationReason::TxtRecordValid;
        existing.next_check_at = Some(Utc::now() + chrono::Duration::hours(1));
        store.store_domain(&existing).await.unwrap();

        let before = Utc::now();
        let result = register_domain(&store, registration("d1", Some("v1"), true)).await.unwrap();
        assert!(matches!(result, Registration::Refreshed(_)));

        let stored = store.get_domain("d1").await.unwrap().unwrap();
        assert_eq!(stored.txt_challenge_value.as_deref(), Some("v1"));
        assert!(stored.skip_dns_checks);
        assert_eq!(stored.status, VerificationStatus::Verified);
        assert_eq!(stored.verification_reason, VerificationReason::TxtRecordValid);
        assert!(stored.next_check_at.unwrap() <= Utc::now() && stored.next_check_at.unwrap() >= before);
    }

    #[tokio::test]
    async fn register_different_id_replaces_leftover() {
        let store = InMemoryDomainStore::default();
        let mut leftover = registration("old", Some("v1"), false);
        leftover.status = VerificationStatus::Verified;
        store.store_domain(&leftover).await.unwrap();

        let result = register_domain(&store, registration("new", Some("v1"), false)).await.unwrap();
        assert!(matches!(result, Registration::Replaced(_)));

        assert!(store.get_domain("old").await.unwrap().is_none());
        let stored = store.get_domain("new").await.unwrap().unwrap();
        assert_eq!(stored.status, VerificationStatus::Pending);
        assert_eq!(stored.txt_challenge_value.as_deref(), Some("v1"));
    }

    #[tokio::test]
    async fn register_same_name_other_owner_is_separate() {
        let store = InMemoryDomainStore::default();
        store.store_domain(&registration("d1", Some("v1"), false)).await.unwrap();
        let other = Domain { owner_id: "o2".into(), ..registration("d2", Some("v2"), false) };

        let result = register_domain(&store, other).await.unwrap();
        assert!(matches!(result, Registration::Created(_)));
        assert!(store.get_domain("d1").await.unwrap().is_some());
        assert!(store.get_domain("d2").await.unwrap().is_some());
    }

    /// What every store must do when copies of the service take domains.
    pub(crate) async fn check_taking(store: &(dyn DomainStore + Send + Sync)) {
        let now = DateTime::from_timestamp_millis(Utc::now().timestamp_millis()).unwrap();
        let until = now + CHECK_LIMIT;
        let id = || uuid::Uuid::new_v4().to_string();
        let (due, never, later) = (id(), id(), id());
        for (id, next) in [(&due, Some(now)), (&never, None), (&later, Some(now + chrono::Duration::minutes(1)))] {
            let domain = Domain { next_check_at: next, ..Domain::new(id.clone(), id.clone(), "o".into()) };
            store.store_domain(&domain).await.unwrap();
        }

        for id in [&due, &never] {
            let attempts = futures::future::join_all((0..20).map(|_| store.take_for_check(id, now, until))).await;
            let taken: Vec<_> = attempts.into_iter().filter_map(|a| a.unwrap()).collect();
            assert_eq!(taken.len(), 1, "one of 20 attempts at the same time");
            assert_eq!((taken[0].id.as_str(), taken[0].next_check_at), (id.as_str(), Some(until)));
        }
        assert!(store.take_for_check(&later, now, until).await.unwrap().is_none(), "isn't due");
        assert!(store.take_for_check("missing", now, until).await.unwrap().is_none());
        assert!(store.get_domain("missing").await.unwrap().is_none(), "was created");

        // Its copy was killed: due again when its time is over.
        let just_before = until - chrono::Duration::milliseconds(1);
        assert!(store.take_for_check(&due, just_before, until).await.unwrap().is_none());
        let again = until + CHECK_LIMIT;
        let mut checked = store.take_for_check(&due, until, again).await.unwrap().unwrap();

        checked.status = VerificationStatus::Verified;
        checked.next_check_at = Some(again + CHECK_LIMIT);
        assert!(!store.finish_check(&checked, Some(until)).await.unwrap(), "the first copy is late");
        assert_eq!(store.get_domain(&due).await.unwrap().unwrap().status, VerificationStatus::Pending);
        assert!(store.finish_check(&checked, Some(again)).await.unwrap());
        assert_eq!(store.get_domain(&due).await.unwrap().unwrap().status, VerificationStatus::Verified);

        store.delete_domain(&due).await.unwrap();
        assert!(!store.finish_check(&checked, checked.next_check_at).await.unwrap());
        assert!(store.get_domain(&due).await.unwrap().is_none(), "a deleted domain came back");
    }

    #[tokio::test]
    async fn the_store_for_tests_takes_domains_as_the_others_do() {
        check_taking(&InMemoryDomainStore::default()).await;
    }
}
