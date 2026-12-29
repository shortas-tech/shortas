//! One re-sync pass over the subscriptions that are not in a final state.

use api::application::services::{BillingService, SyncOutcome};
use api::domain::entities::Result;
use api::domain::traits::SubscriptionRepository;
use shortas_common::shutdown::CancellationToken;
use tracing::{info, warn};

/// What one pass did.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct RunReport {
    pub synced: usize,
    pub plan_changes: usize,
    pub failed: usize,
}

/// Sync every user whose subscription is still open. A failing user is logged
/// and skipped; only failing to list the users fails the pass. Cancelling
/// `stop` ends it after the current user.
pub async fn run_once(
    billing: &BillingService,
    subscriptions: &dyn SubscriptionRepository,
    stop: &CancellationToken,
) -> Result<RunReport> {
    let users = subscriptions.due_for_resync().await?;
    let mut report = RunReport::default();
    for user in users {
        if stop.is_cancelled() {
            break;
        }
        match billing.sync_user(&user).await {
            Ok(SyncOutcome::Synced { plan_changed, .. }) => {
                report.synced += 1;
                report.plan_changes += usize::from(plan_changed);
            }
            Ok(SyncOutcome::NoSubscription) => report.synced += 1,
            Err(e) => {
                report.failed += 1;
                warn!(user_id = %user, error = %e.message, "billing re-sync failed for user");
            }
        }
    }
    info!(synced = report.synced, plan_changes = report.plan_changes, failed = report.failed, "billing re-sync pass done");
    Ok(report)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::sync::Arc;

    use api::domain::entities::{ApiError, Plan};
    use api::domain::traits::{MockBillingProvider, MockPlanRepository, MockSubscriptionRepository, ProviderSubscription};

    use super::*;

    fn plan(id: u128, key: &str) -> Plan {
        Plan {
            id: uuid_from(id),
            key: key.into(),
            name: key.into(),
            price: None,
            is_default: key == "free",
            entitlements: Default::default(),
            created_at: Default::default(),
            updated_at: Default::default(),
        }
    }

    fn uuid_from(n: u128) -> uuid::Uuid {
        uuid::Uuid::from_u128(n)
    }

    fn active() -> ProviderSubscription {
        ProviderSubscription {
            id: "s".into(),
            status: "active".into(),
            customer_id: "c".into(),
            product_id: "prod_pro".into(),
            started_at: None,
            created_at: Default::default(),
            current_period_end: None,
            cancel_at_period_end: false,
        }
    }

    #[tokio::test]
    async fn one_failing_user_does_not_stop_the_pass() {
        let mut provider = MockBillingProvider::new();
        provider.expect_list_subscriptions().returning(|user| match user {
            "broken" => Err(ApiError::external_service("Polar returned 500")),
            "gone" => Ok(vec![]),
            _ => Ok(vec![active()]),
        });
        let mut plans = MockPlanRepository::new();
        plans.expect_list().returning(|| Ok(vec![plan(1, "free"), plan(2, "pro")]));
        let mut subs = MockSubscriptionRepository::new();
        subs.expect_due_for_resync().returning(|| Ok(vec!["a".into(), "broken".into(), "b".into(), "gone".into()]));
        subs.expect_get().returning(|_| Ok(None));
        subs.expect_save().returning(|s, _| Ok(s.user_id == "a"));
        let subs = Arc::new(subs);
        let billing = BillingService::new(
            Arc::new(provider),
            subs.clone(),
            Arc::new(plans),
            BTreeMap::from([("pro".to_string(), "prod_pro".to_string())]),
        )
        .await
        .unwrap();

        let report = run_once(&billing, subs.as_ref(), &CancellationToken::new()).await.unwrap();
        assert_eq!(report, RunReport { synced: 3, plan_changes: 1, failed: 1 });
    }

    #[tokio::test]
    async fn failing_to_list_users_fails_the_pass() {
        let mut subs = MockSubscriptionRepository::new();
        subs.expect_due_for_resync().returning(|| Err(ApiError::internal("db down")));
        let mut plans = MockPlanRepository::new();
        plans.expect_list().returning(|| Ok(vec![]));
        let subs = Arc::new(subs);
        let billing =
            BillingService::new(Arc::new(MockBillingProvider::new()), subs.clone(), Arc::new(plans), BTreeMap::new())
                .await
                .unwrap();
        assert!(run_once(&billing, subs.as_ref(), &CancellationToken::new()).await.is_err());
    }
}
