//! Paid subscriptions: keeps each user's plan in step with their Polar
//! subscription, and starts checkouts and portal sessions.
//!
//! The subscription sets the plan whenever it changes; grants keep replacing
//! plan values regardless. Users who never subscribed have no stored
//! subscription and are left to admins.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

use moka::future::Cache;

use serde::Serialize;
use serde_json::Value;
use tracing::{error, info, warn};

use crate::domain::entities::{ApiError, ErrorCode, Result, Subscription};
use crate::domain::traits::{BillingProvider, PlanRepository, ProviderSubscription, SubscriptionRepository};

use super::webhook_signature::{verify_webhook, WebhookError, WebhookHeaders};

/// Whether a subscription in `status` gives its plan. Polar keeps a
/// subscription cancelled at period end `active` until the period ends, and
/// `past_due` while it retries a failed renewal.
pub fn gives_access(status: &str) -> bool {
    matches!(status, "active" | "trialing" | "past_due")
}

/// The subscription that decides the user's plan: the latest started one that
/// gives access, otherwise the most recent one.
pub fn current_subscription(subscriptions: &[ProviderSubscription]) -> Option<&ProviderSubscription> {
    let started = |s: &&ProviderSubscription| (s.started_at.unwrap_or(s.created_at), s.created_at);
    subscriptions
        .iter()
        .filter(|s| gives_access(&s.status))
        .max_by_key(started)
        .or_else(|| subscriptions.iter().max_by_key(started))
}

/// What one sync did, for logs and tests.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SyncOutcome {
    /// Polar has no subscription for the user; nothing was stored or changed.
    NoSubscription,
    /// The subscription was stored; `plan_changed` says whether the user moved.
    Synced { status: String, plan_changed: bool },
}

/// The billing part of a user's plan view.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BillingSummary {
    pub enabled: bool,
    /// Plan keys a checkout can be started for, the cheapest plan first.
    pub purchasable: Vec<String>,
    pub subscription: Option<SubscriptionSummary>,
}

impl BillingSummary {
    pub fn disabled() -> Self {
        Self { enabled: false, purchasable: Vec::new(), subscription: None }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SubscriptionSummary {
    pub status: String,
    /// The plan the subscription's product is linked to, if any.
    pub plan_key: Option<String>,
    pub gives_access: bool,
    pub current_period_end: Option<chrono::DateTime<chrono::Utc>>,
    pub cancel_at_period_end: bool,
}

pub struct BillingService {
    provider: Arc<dyn BillingProvider>,
    subscriptions: Arc<dyn SubscriptionRepository>,
    plans: Arc<dyn PlanRepository>,
    /// Plan key -> product id, only for keys that name an existing plan.
    products: BTreeMap<String, String>,
    /// The keys of `products`, the cheapest plan first.
    purchasable: Vec<String>,
    webhook_secret: String,
    /// Users synced on request recently; `?sync=1` is ignored for them.
    recent_syncs: Cache<String, ()>,
}

/// How often one user can trigger a sync from the dashboard.
const SYNC_ON_REQUEST_INTERVAL: Duration = Duration::from_secs(5);

impl BillingService {
    /// `products` is the configured plan key -> product id map. Keys that name
    /// no plan are logged and left out, so they cannot be bought.
    pub async fn new(
        provider: Arc<dyn BillingProvider>,
        subscriptions: Arc<dyn SubscriptionRepository>,
        plans: Arc<dyn PlanRepository>,
        products: BTreeMap<String, String>,
    ) -> Result<Self> {
        let mut known = plans.list().await?;
        let products: BTreeMap<String, String> = products
            .into_iter()
            .filter(|(key, _)| {
                let ok = known.iter().any(|p| &p.key == key);
                if !ok {
                    error!(plan_key = %key, "billing.polar.products names a plan that does not exist; it cannot be bought");
                }
                ok
            })
            .collect();
        // Plans without a price come last.
        known.sort_by_key(|p| p.price.as_ref().map_or(i64::MAX, |price| price.amount_cents));
        let purchasable = known.into_iter().map(|p| p.key).filter(|key| products.contains_key(key)).collect();
        Ok(Self {
            provider,
            subscriptions,
            plans,
            products,
            purchasable,
            webhook_secret: String::new(),
            recent_syncs: Cache::builder().time_to_live(SYNC_ON_REQUEST_INTERVAL).max_capacity(100_000).build(),
        })
    }

    /// The secret Polar signs webhook deliveries with. Without one, every
    /// delivery is rejected.
    pub fn with_webhook_secret(mut self, secret: impl Into<String>) -> Self {
        self.webhook_secret = secret.into();
        self
    }

    /// Check a delivery's Standard Webhooks signature.
    pub fn verify_webhook(&self, headers: &WebhookHeaders<'_>, body: &[u8]) -> std::result::Result<(), WebhookError> {
        if self.webhook_secret.is_empty() {
            return Err(WebhookError::BadSignature);
        }
        verify_webhook(&self.webhook_secret, headers, body, chrono::Utc::now())
    }

    /// Sync when the dashboard asks (after checkout), at most once per user
    /// every few seconds. Failures are logged, not returned: the plan view
    /// still answers from what is stored.
    pub async fn sync_on_request(&self, user_id: &str) {
        if self.recent_syncs.contains_key(user_id) {
            return;
        }
        self.recent_syncs.insert(user_id.to_string(), ()).await;
        if let Err(e) = self.sync_user(user_id).await {
            warn!(user_id, error = %e.message, "sync on request failed");
        }
    }

    /// Plan keys a checkout can be started for, the cheapest plan first. The
    /// dashboard offers those after the user's own as upgrades.
    pub fn purchasable(&self) -> Vec<String> {
        self.purchasable.clone()
    }

    /// Whether the plan is linked to a product, so that it can be bought.
    pub fn is_linked(&self, plan_key: &str) -> bool {
        self.products.contains_key(plan_key)
    }

    fn plan_key_of(&self, product_id: &str) -> Option<&str> {
        self.products.iter().find(|(_, p)| p.as_str() == product_id).map(|(k, _)| k.as_str())
    }

    /// Bring the user's stored subscription and plan to their current state in
    /// Polar. Safe to repeat, and independent of which event triggered it.
    pub async fn sync_user(&self, user_id: &str) -> Result<SyncOutcome> {
        let subscriptions = self.provider.list_subscriptions(user_id).await?;
        let Some(current) = current_subscription(&subscriptions) else {
            if self.subscriptions.get(user_id).await?.is_some() {
                warn!(user_id, "Polar reports no subscription for a user with a stored one; left unchanged");
            }
            return Ok(SyncOutcome::NoSubscription);
        };

        let plan_id = match self.plan_key_of(&current.product_id) {
            None => {
                warn!(user_id, product_id = %current.product_id, "subscription to a product no plan is linked to; plan unchanged");
                None
            }
            Some(key) if gives_access(&current.status) => {
                let plan = self.plans.list().await?.into_iter().find(|p| p.key == key);
                Some(plan.ok_or_else(|| ApiError::internal(format!("Plan '{key}' is missing")))?.id)
            }
            Some(_) => Some(self.plans.default_plan().await?.id),
        };

        let stored = Subscription {
            user_id: user_id.to_string(),
            customer_id: current.customer_id.clone(),
            subscription_id: current.id.clone(),
            product_id: current.product_id.clone(),
            status: current.status.clone(),
            current_period_end: current.current_period_end,
            cancel_at_period_end: current.cancel_at_period_end,
        };
        let plan_changed = self.subscriptions.save(&stored, plan_id).await?;
        if plan_changed {
            info!(user_id, status = %current.status, "plan changed by subscription");
        }
        Ok(SyncOutcome::Synced { status: current.status.clone(), plan_changed })
    }

    /// Start a checkout for `plan_key`, with the user's email filled in when
    /// known. Refused while a subscription gives access.
    pub async fn start_checkout(&self, user_id: &str, email: Option<String>, plan_key: &str) -> Result<String> {
        let product_id = self.products.get(plan_key).ok_or_else(|| {
            ApiError::new(ErrorCode::UnprocessableEntity, format!("Plan '{plan_key}' cannot be bought"))
        })?;
        if let Some(s) = self.subscriptions.get(user_id).await? {
            if gives_access(&s.status) {
                return Err(ApiError::conflict("You already have a subscription; manage it from the billing portal"));
            }
        }
        self.provider.create_checkout(product_id, user_id, email).await
    }

    /// Open the customer portal. Only for users who have subscribed before.
    pub async fn portal(&self, user_id: &str) -> Result<String> {
        if self.subscriptions.get(user_id).await?.is_none() {
            return Err(ApiError::not_found("Subscription", user_id));
        }
        self.provider.create_portal_session(user_id).await
    }

    /// The billing block of the user's plan view.
    pub async fn summary(&self, user_id: &str) -> Result<BillingSummary> {
        let subscription = self.subscriptions.get(user_id).await?.map(|s| SubscriptionSummary {
            plan_key: self.plan_key_of(&s.product_id).map(str::to_string),
            gives_access: gives_access(&s.status),
            status: s.status,
            current_period_end: s.current_period_end,
            cancel_at_period_end: s.cancel_at_period_end,
        });
        Ok(BillingSummary { enabled: true, purchasable: self.purchasable(), subscription })
    }

    /// Whether the user has ever had a subscription (their plan is then
    /// managed by billing).
    pub async fn has_subscription(&self, user_id: &str) -> Result<bool> {
        Ok(self.subscriptions.get(user_id).await?.is_some())
    }
}

/// Webhook event types that can change a user's subscription.
pub fn webhook_event_is_relevant(event_type: &str) -> bool {
    event_type.starts_with("subscription.") || event_type == "customer.state_changed"
}

/// The Shortas user a webhook event is about (the external customer id).
pub fn webhook_user(event: &Value) -> Option<String> {
    let data = event.get("data")?;
    let external = match event.get("type")?.as_str()? {
        "customer.state_changed" => data.get("external_id"),
        _ => data.get("customer").and_then(|c| c.get("external_id")),
    };
    external?.as_str().filter(|s| !s.is_empty()).map(str::to_string)
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{TimeZone, Utc};

    fn sub(id: &str, status: &str, day: u32) -> ProviderSubscription {
        let at = Utc.with_ymd_and_hms(2026, 11, day, 0, 0, 0).unwrap();
        ProviderSubscription {
            id: id.into(),
            status: status.into(),
            customer_id: "cus".into(),
            product_id: "prod_pro".into(),
            started_at: Some(at),
            created_at: at,
            current_period_end: None,
            cancel_at_period_end: false,
        }
    }

    #[test]
    fn access_by_status() {
        for status in ["active", "trialing", "past_due"] {
            assert!(gives_access(status), "{status}");
        }
        for status in ["canceled", "unpaid", "incomplete", "incomplete_expired", "paused", "trial_ended", ""] {
            assert!(!gives_access(status), "{status}");
        }
    }

    #[test]
    fn cancelled_at_period_end_still_gives_access() {
        let mut s = sub("s", "active", 1);
        s.cancel_at_period_end = true;
        assert_eq!(current_subscription(&[s.clone()]), Some(&s));
        assert!(gives_access(&s.status));
    }

    #[test]
    fn none_without_subscriptions() {
        assert_eq!(current_subscription(&[]), None);
    }

    #[test]
    fn access_beats_a_newer_ended_subscription() {
        let subs = [sub("old-active", "active", 1), sub("new-canceled", "canceled", 20)];
        assert_eq!(current_subscription(&subs).unwrap().id, "old-active");
    }

    #[test]
    fn latest_started_wins_among_those_giving_access() {
        let subs = [sub("a", "active", 1), sub("b", "past_due", 10), sub("c", "canceled", 20)];
        assert_eq!(current_subscription(&subs).unwrap().id, "b");
    }

    #[test]
    fn most_recent_when_none_gives_access() {
        let subs = [sub("a", "canceled", 1), sub("b", "unpaid", 10), sub("c", "incomplete_expired", 5)];
        assert_eq!(current_subscription(&subs).unwrap().id, "b");
    }

    // ── BillingService ──────────────────────────────────────────────

    use crate::domain::entities::{BillingInterval, Plan, PlanPrice};
    use crate::domain::traits::{MockBillingProvider, MockPlanRepository, MockSubscriptionRepository};
    use mockall::predicate::eq;
    use std::sync::Mutex;
    use uuid::Uuid;

    const FREE: Uuid = Uuid::from_u128(1);
    const PRO: Uuid = Uuid::from_u128(2);

    fn plan(id: Uuid, key: &str, is_default: bool) -> Plan {
        Plan {
            id,
            key: key.into(),
            name: key.into(),
            price: None,
            is_default,
            entitlements: Default::default(),
            created_at: Utc::now(),
            updated_at: Utc::now(),
        }
    }

    fn plans() -> MockPlanRepository {
        let mut plans = MockPlanRepository::new();
        plans.expect_list().returning(|| Ok(vec![plan(FREE, "free", true), plan(PRO, "pro", false)]));
        plans.expect_default_plan().returning(|| Ok(plan(FREE, "free", true)));
        plans
    }

    fn products() -> BTreeMap<String, String> {
        BTreeMap::from([("pro".to_string(), "prod_pro".to_string())])
    }

    fn provider_with(subs: Vec<ProviderSubscription>) -> MockBillingProvider {
        let mut provider = MockBillingProvider::new();
        provider.expect_list_subscriptions().with(eq("user-1")).returning(move |_| Ok(subs.clone()));
        provider
    }

    type Saves = Arc<Mutex<Vec<(Subscription, Option<Uuid>)>>>;

    /// A repository that records what each save stored and which plan it set.
    fn recording_repo(saved: Saves, existing: Option<Subscription>) -> MockSubscriptionRepository {
        let mut repo = MockSubscriptionRepository::new();
        repo.expect_get().returning(move |_| Ok(existing.clone()));
        repo.expect_save().returning(move |s, plan| {
            let mut saved = saved.lock().unwrap();
            // Report a change only when the plan differs from the last one set.
            let changed = plan.is_some() && saved.iter().rev().find_map(|(_, p)| *p) != plan;
            saved.push((s.clone(), plan));
            Ok(changed)
        });
        repo
    }

    async fn service(provider: MockBillingProvider, repo: MockSubscriptionRepository) -> BillingService {
        BillingService::new(Arc::new(provider), Arc::new(repo), Arc::new(plans()), products()).await.unwrap()
    }

    fn pro(status: &str) -> ProviderSubscription {
        sub("s1", status, 1)
    }

    async fn sync(subs: Vec<ProviderSubscription>) -> (SyncOutcome, Vec<(Subscription, Option<Uuid>)>) {
        let saved = Arc::new(Mutex::new(Vec::new()));
        let svc = service(provider_with(subs), recording_repo(saved.clone(), None)).await;
        let outcome = svc.sync_user("user-1").await.unwrap();
        let saved = saved.lock().unwrap().clone();
        (outcome, saved)
    }

    #[tokio::test]
    async fn activation_moves_the_user_to_pro() {
        let (outcome, saved) = sync(vec![pro("active")]).await;
        assert_eq!(outcome, SyncOutcome::Synced { status: "active".into(), plan_changed: true });
        assert_eq!(saved.len(), 1);
        assert_eq!(saved[0].1, Some(PRO));
        assert_eq!(saved[0].0.subscription_id, "s1");
        assert_eq!(saved[0].0.customer_id, "cus");
    }

    #[tokio::test]
    async fn cancelled_within_period_keeps_pro() {
        let mut s = pro("active");
        s.cancel_at_period_end = true;
        s.current_period_end = Some(Utc.with_ymd_and_hms(2026, 12, 31, 0, 0, 0).unwrap());
        let (_, saved) = sync(vec![s]).await;
        assert_eq!(saved[0].1, Some(PRO));
        assert!(saved[0].0.cancel_at_period_end);
        assert_eq!(saved[0].0.current_period_end, Some(Utc.with_ymd_and_hms(2026, 12, 31, 0, 0, 0).unwrap()));
    }

    #[tokio::test]
    async fn past_due_keeps_pro() {
        let (_, saved) = sync(vec![pro("past_due")]).await;
        assert_eq!(saved[0].1, Some(PRO));
        assert_eq!(saved[0].0.status, "past_due");
    }

    #[tokio::test]
    async fn revoked_moves_the_user_to_the_default_plan() {
        for status in ["canceled", "unpaid"] {
            let (_, saved) = sync(vec![pro(status)]).await;
            assert_eq!(saved[0].1, Some(FREE), "{status}");
        }
    }

    #[tokio::test]
    async fn unknown_product_leaves_the_plan_unchanged() {
        let mut s = pro("active");
        s.product_id = "prod_other".into();
        let (outcome, saved) = sync(vec![s]).await;
        assert_eq!(saved[0].1, None, "no plan is set");
        assert_eq!(outcome, SyncOutcome::Synced { status: "active".into(), plan_changed: false });
    }

    #[tokio::test]
    async fn repeated_sync_reports_no_second_change() {
        let saved = Arc::new(Mutex::new(Vec::new()));
        let svc = service(provider_with(vec![pro("active")]), recording_repo(saved.clone(), None)).await;
        assert_eq!(svc.sync_user("user-1").await.unwrap(), SyncOutcome::Synced { status: "active".into(), plan_changed: true });
        assert_eq!(svc.sync_user("user-1").await.unwrap(), SyncOutcome::Synced { status: "active".into(), plan_changed: false });
        // The repository only queues a reconcile when the plan changes
        // (subscription_repo::tests::save_is_idempotent_and_reconciles_only_on_change).
    }

    #[tokio::test]
    async fn polar_failure_is_returned_for_a_retry() {
        let mut provider = MockBillingProvider::new();
        provider.expect_list_subscriptions().returning(|_| Err(ApiError::external_service("down")));
        let mut repo = MockSubscriptionRepository::new();
        repo.expect_save().never();
        let svc = service(provider, repo).await;
        assert_eq!(svc.sync_user("user-1").await.unwrap_err().code, ErrorCode::ExternalServiceError);
    }

    // ── 3.2: order independence and precedence ──

    #[tokio::test]
    async fn older_activation_event_after_revocation_keeps_the_default_plan() {
        // The revocation was processed; now an older `subscription.active`
        // delivery arrives. Only its user id is used; Polar's current state
        // (canceled) decides.
        let stale_event = serde_json::json!({
            "type": "subscription.active",
            "data": { "id": "s1", "status": "active", "customer": { "external_id": "user-1" } }
        });
        assert!(webhook_event_is_relevant("subscription.active"));
        let user = webhook_user(&stale_event).unwrap();
        assert_eq!(user, "user-1");
        let (_, saved) = sync(vec![pro("canceled")]).await;
        assert_eq!(saved[0].1, Some(FREE));
        assert_eq!(saved[0].0.status, "canceled");
    }

    #[tokio::test]
    async fn admin_change_on_a_subscriber_is_overwritten_by_the_next_sync() {
        // An admin moved the subscriber to Free; the last plan billing set was Pro.
        let saved = Arc::new(Mutex::new(Vec::new()));
        let mut repo = MockSubscriptionRepository::new();
        repo.expect_get().returning(|_| Ok(None));
        let rec = saved.clone();
        repo.expect_save().returning(move |s, plan| {
            rec.lock().unwrap().push((s.clone(), plan));
            Ok(true) // the user's plan (Free, set by the admin) differs from Pro
        });
        let svc = service(provider_with(vec![pro("active")]), repo).await;
        let outcome = svc.sync_user("user-1").await.unwrap();
        assert_eq!(outcome, SyncOutcome::Synced { status: "active".into(), plan_changed: true });
        assert_eq!(saved.lock().unwrap()[0].1, Some(PRO));
    }

    #[tokio::test]
    async fn user_without_a_subscription_is_never_touched() {
        let mut repo = MockSubscriptionRepository::new();
        repo.expect_get().returning(|_| Ok(None));
        repo.expect_save().never();
        let svc = service(provider_with(vec![]), repo).await;
        assert_eq!(svc.sync_user("user-1").await.unwrap(), SyncOutcome::NoSubscription);
    }

    #[test]
    fn webhook_user_from_each_event_shape() {
        let state = serde_json::json!({ "type": "customer.state_changed", "data": { "external_id": "u2", "active_subscriptions": [] } });
        assert_eq!(webhook_user(&state).as_deref(), Some("u2"));
        let no_external = serde_json::json!({ "type": "subscription.updated", "data": { "customer": { "external_id": null } } });
        assert_eq!(webhook_user(&no_external), None);
        assert!(!webhook_event_is_relevant("order.paid"));
        assert!(webhook_event_is_relevant("subscription.revoked"));
    }

    // ── 3.3: configured plan keys ──

    /// Collects log output while `f` runs.
    async fn logs_of<F: std::future::Future>(f: F) -> (F::Output, String) {
        #[derive(Clone, Default)]
        struct Buf(Arc<Mutex<Vec<u8>>>);
        impl std::io::Write for Buf {
            fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
                self.0.lock().unwrap().extend_from_slice(b);
                Ok(b.len())
            }
            fn flush(&mut self) -> std::io::Result<()> {
                Ok(())
            }
        }
        let buf = Buf::default();
        let writer = buf.clone();
        let subscriber = tracing_subscriber::fmt().with_writer(move || writer.clone()).with_ansi(false).finish();
        let _guard = tracing::subscriber::set_default(subscriber);
        let out = f.await;
        let text = String::from_utf8(buf.0.lock().unwrap().clone()).unwrap();
        (out, text)
    }

    #[tokio::test]
    async fn unknown_configured_plan_key_is_logged_and_not_purchasable() {
        let mut configured = products();
        configured.insert("ghost".into(), "prod_ghost".into());
        let mut repo = MockSubscriptionRepository::new();
        repo.expect_get().returning(|_| Ok(None));
        let provider = MockBillingProvider::new();
        let (svc, logs) =
            logs_of(BillingService::new(Arc::new(provider), Arc::new(repo), Arc::new(plans()), configured)).await;
        let svc = svc.unwrap();
        assert!(logs.contains("ERROR") && logs.contains("ghost"), "{logs}");
        assert_eq!(svc.purchasable(), vec!["pro".to_string()]);
        let err = svc.start_checkout("user-1", None, "ghost").await.unwrap_err();
        assert_eq!(err.code, ErrorCode::UnprocessableEntity);
    }

    #[tokio::test]
    async fn sync_on_request_is_throttled_per_user() {
        let mut provider = MockBillingProvider::new();
        provider.expect_list_subscriptions().times(1).returning(|_| Ok(vec![]));
        let mut repo = MockSubscriptionRepository::new();
        repo.expect_get().returning(|_| Ok(None));
        let svc = service(provider, repo).await;
        svc.sync_on_request("user-1").await;
        svc.sync_on_request("user-1").await; // within the interval: skipped
    }

    #[tokio::test]
    async fn webhooks_are_rejected_without_a_secret() {
        let svc = service(MockBillingProvider::new(), MockSubscriptionRepository::new()).await;
        let headers = WebhookHeaders { id: Some("m"), timestamp: Some("1"), signature: Some("v1,x") };
        assert_eq!(svc.verify_webhook(&headers, b"{}"), Err(WebhookError::BadSignature));
    }

    // ── checkout and portal ──

    fn stored(status: &str) -> Subscription {
        Subscription {
            user_id: "user-1".into(),
            customer_id: "cus".into(),
            subscription_id: "s1".into(),
            product_id: "prod_pro".into(),
            status: status.into(),
            current_period_end: None,
            cancel_at_period_end: false,
        }
    }

    #[tokio::test]
    async fn checkout_for_a_free_user() {
        let mut provider = MockBillingProvider::new();
        provider
            .expect_create_checkout()
            .with(eq("prod_pro"), eq("user-1"), eq(Some("ann@example.com".to_string())))
            .returning(|_, _, _| Ok("https://polar.test/c".into()));
        let mut repo = MockSubscriptionRepository::new();
        repo.expect_get().returning(|_| Ok(Some(stored("canceled"))));
        let svc = service(provider, repo).await;
        assert_eq!(svc.start_checkout("user-1", Some("ann@example.com".into()), "pro").await.unwrap(), "https://polar.test/c");
    }

    #[tokio::test]
    async fn checkout_refused_while_subscribed() {
        let mut provider = MockBillingProvider::new();
        provider.expect_create_checkout().never();
        let mut repo = MockSubscriptionRepository::new();
        repo.expect_get().returning(|_| Ok(Some(stored("past_due"))));
        let svc = service(provider, repo).await;
        assert_eq!(svc.start_checkout("user-1", None, "pro").await.unwrap_err().code, ErrorCode::Conflict);
    }

    #[tokio::test]
    async fn portal_needs_a_subscription() {
        let mut provider = MockBillingProvider::new();
        provider.expect_create_portal_session().returning(|_| Ok("https://polar.test/portal".into()));
        let mut repo = MockSubscriptionRepository::new();
        repo.expect_get().with(eq("user-1")).returning(|_| Ok(Some(stored("active"))));
        repo.expect_get().with(eq("user-2")).returning(|_| Ok(None));
        let svc = service(provider, repo).await;
        assert_eq!(svc.portal("user-1").await.unwrap(), "https://polar.test/portal");
        assert_eq!(svc.portal("user-2").await.unwrap_err().code, ErrorCode::NotFound);
    }

    #[tokio::test]
    async fn summary_reports_the_stored_subscription() {
        let mut repo = MockSubscriptionRepository::new();
        let mut s = stored("active");
        s.cancel_at_period_end = true;
        repo.expect_get().returning(move |_| Ok(Some(s.clone())));
        let svc = service(MockBillingProvider::new(), repo).await;
        let summary = svc.summary("user-1").await.unwrap();
        assert!(summary.enabled);
        assert_eq!(summary.purchasable, vec!["pro".to_string()]);
        let sub = summary.subscription.unwrap();
        assert_eq!(sub.plan_key.as_deref(), Some("pro"));
        assert!(sub.gives_access && sub.cancel_at_period_end);
    }

    #[test]
    fn never_started_falls_back_to_creation_time() {
        let mut incomplete = sub("inc", "incomplete", 25);
        incomplete.started_at = None;
        let subs = [sub("a", "canceled", 1), incomplete];
        assert_eq!(current_subscription(&subs).unwrap().id, "inc");
    }

    // ── two paid plans ──

    const AGENCY: Uuid = Uuid::from_u128(3);

    async fn service_with_agency(provider: MockBillingProvider, repo: MockSubscriptionRepository) -> BillingService {
        let priced = |id, key, cents| Plan {
            price: Some(PlanPrice { amount_cents: cents, currency: "EUR".into(), interval: BillingInterval::Month }),
            ..plan(id, key, false)
        };
        let mut plans = MockPlanRepository::new();
        plans
            .expect_list()
            .returning(move || Ok(vec![priced(AGENCY, "agency", 4900), plan(FREE, "free", true), priced(PRO, "pro", 900)]));
        let mut products = products();
        products.insert("agency".into(), "prod_agency".into());
        BillingService::new(Arc::new(provider), Arc::new(repo), Arc::new(plans), products).await.unwrap()
    }

    #[tokio::test]
    async fn purchasable_plans_start_with_the_cheapest() {
        let svc = service_with_agency(MockBillingProvider::new(), MockSubscriptionRepository::new()).await;
        assert_eq!(svc.purchasable(), vec!["pro".to_string(), "agency".to_string()]);
        let svc = service(MockBillingProvider::new(), MockSubscriptionRepository::new()).await;
        assert_eq!(svc.purchasable(), vec!["pro".to_string()], "Agency is not linked");
    }

    #[tokio::test]
    async fn a_changed_product_moves_the_subscriber() {
        let mut changed = pro("active");
        changed.product_id = "prod_agency".into();
        let saved = Arc::new(Mutex::new(Vec::new()));
        let svc = service_with_agency(provider_with(vec![changed]), recording_repo(saved.clone(), Some(stored("active")))).await;
        svc.sync_user("user-1").await.unwrap();
        let saved = saved.lock().unwrap().clone();
        assert_eq!((saved[0].1, saved[0].0.subscription_id.as_str()), (Some(AGENCY), "s1"), "same subscription, new plan");
    }

    #[tokio::test]
    async fn a_pro_subscriber_gets_no_second_checkout_for_agency() {
        let mut provider = MockBillingProvider::new();
        provider.expect_create_checkout().never();
        let mut repo = MockSubscriptionRepository::new();
        repo.expect_get().returning(|_| Ok(Some(stored("active"))));
        let svc = service_with_agency(provider, repo).await;
        assert_eq!(svc.start_checkout("user-1", None, "agency").await.unwrap_err().code, ErrorCode::Conflict);
    }
}
