//! Resolves what an owner is entitled to, and checks actions against it.
//!
//! Entitlements follow the owner: a workspace's are its Owner's, and a
//! user-owned resource's are that user's. The acting user's own plan never
//! matters inside someone else's workspace.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

use chrono::{DateTime, Datelike, NaiveDate, TimeZone, Utc};
use moka::future::Cache;
use serde::Serialize;
use tracing::warn;
use uuid::Uuid;

use crate::domain::entities::{
    ApiError, EntitlementKey, EntitlementValue, Entitlements, Plan, ResourceUsage, Result,
};
use crate::domain::traits::{ClickCounter, PlanRepository, WorkspaceRepository};

/// How long a counted month-to-date is reused for one owner.
const CLICK_USAGE_TTL: Duration = Duration::from_secs(60);

/// An owner's clicks in the current calendar month (UTC).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct ClickUsage {
    /// `None` when the click store could not be reached.
    pub used: Option<u64>,
    /// When the count starts again from zero.
    pub resets_at: DateTime<Utc>,
}

/// The first day of `now`'s month and the instant the next month starts.
pub fn click_month(now: DateTime<Utc>) -> (NaiveDate, DateTime<Utc>) {
    let first = NaiveDate::from_ymd_opt(now.year(), now.month(), 1).expect("day 1 exists");
    let (y, m) = if now.month() == 12 { (now.year() + 1, 1) } else { (now.year(), now.month() + 1) };
    let next = Utc.from_utc_datetime(&NaiveDate::from_ymd_opt(y, m, 1).expect("day 1 exists").and_hms_opt(0, 0, 0).unwrap());
    (first, next)
}

/// A user's plan as they see it.
#[derive(Debug, Clone, Serialize)]
pub struct PlanSummary {
    pub plan: Plan,
    pub entitlements: Entitlements,
    /// Usage of the limits that count the user's own resources.
    /// `monthly_clicks` is left out while the click count is unknown.
    pub usage: BTreeMap<EntitlementKey, ResourceUsage>,
    /// This month's clicks and when the count resets.
    pub click_usage: ClickUsage,
}

/// The entitlements that apply inside one workspace.
#[derive(Debug, Clone, Serialize)]
pub struct WorkspaceEntitlements {
    pub workspace_id: Uuid,
    pub entitlements: Entitlements,
    pub suspended: bool,
    pub member_usage: ResourceUsage,
    /// The Owner's routes across all their workspaces.
    pub route_usage: ResourceUsage,
    /// The Owner's clicks this month.
    pub click_usage: ClickUsage,
}

pub struct EntitlementService {
    plans: Arc<dyn PlanRepository>,
    workspaces: Arc<dyn WorkspaceRepository>,
    clicks: Option<Arc<dyn ClickCounter>>,
    /// Month-to-date clicks per (owner, first day of month).
    click_cache: Cache<(String, NaiveDate), u64>,
}

impl EntitlementService {
    /// Without a click counter, click usage is unknown and never limits.
    pub fn new(plans: Arc<dyn PlanRepository>, workspaces: Arc<dyn WorkspaceRepository>) -> Self {
        Self {
            plans,
            workspaces,
            clicks: None,
            click_cache: Cache::builder().time_to_live(CLICK_USAGE_TTL).max_capacity(100_000).build(),
        }
    }

    /// Counts clicks for the `monthly_clicks` limit with `clicks`.
    pub fn with_clicks(mut self, clicks: Arc<dyn ClickCounter>) -> Self {
        self.clicks = Some(clicks);
        self
    }

    /// The owner's clicks this month. Unknown, not an error, when the click
    /// store fails: analytics would fail anyway, and an outage must not look
    /// like an upgrade prompt.
    pub async fn click_usage(&self, owner_id: &str) -> ClickUsage {
        self.click_usage_at(owner_id, Utc::now()).await
    }

    pub async fn click_usage_at(&self, owner_id: &str, now: DateTime<Utc>) -> ClickUsage {
        let (first, resets_at) = click_month(now);
        let Some(clicks) = &self.clicks else {
            return ClickUsage { used: None, resets_at };
        };
        let key = (owner_id.to_string(), first);
        if let Some(used) = self.click_cache.get(&key).await {
            return ClickUsage { used: Some(used), resets_at };
        }
        match clicks.clicks_between(owner_id, first, now.date_naive()).await {
            Ok(used) => {
                self.click_cache.insert(key, used).await;
                ClickUsage { used: Some(used), resets_at }
            }
            Err(e) => {
                warn!(owner_id, error = %e, "Could not count monthly clicks; not limiting analytics");
                ClickUsage { used: None, resets_at }
            }
        }
    }

    /// Refused with upgrade required while the owner's clicks this month
    /// exceed their `monthly_clicks` limit. Reaching the limit exactly, an
    /// unlimited plan, or an unknown count never refuses.
    pub async fn require_analytics(&self, owner_id: &str) -> Result<()> {
        let Some(limit) = self.limit(owner_id, EntitlementKey::MonthlyClicks).await? else {
            return Ok(());
        };
        match self.click_usage(owner_id).await.used {
            Some(used) if used > limit => {
                let mut err = ApiError::upgrade_required(
                    EntitlementKey::MonthlyClicks.as_str(),
                    EntitlementValue::Limit(Some(limit)).to_json(),
                    Some(used),
                );
                err.message = format!(
                    "Analytics are paused: {used} clicks this month exceed the plan's limit of {limit}. \
                     Clicks are still redirected and recorded."
                );
                Err(err)
            }
            _ => Ok(()),
        }
    }

    /// `require_analytics` for the Owner of the workspace.
    pub async fn require_workspace_analytics(&self, workspace_id: Uuid) -> Result<()> {
        self.require_analytics(&self.owner_of(workspace_id).await?).await
    }

    /// The owner's plan values with their grants applied. A user the
    /// directory has not recorded yet is on the default plan.
    pub async fn resolve(&self, owner_id: &str) -> Result<Entitlements> {
        let (plan, grants) = match self.plans.user_plan(owner_id).await? {
            Some(up) => (up.plan, up.grants),
            None => (self.plans.default_plan().await?, Vec::new()),
        };
        let grants = grants.into_iter().map(|g| (g.key, g.value)).collect();
        Ok(Entitlements::resolve(plan.key, &plan.entitlements, &grants))
    }

    pub async fn owner_of(&self, workspace_id: Uuid) -> Result<String> {
        self.workspaces
            .get_owner_user_id(workspace_id)
            .await?
            .ok_or_else(|| ApiError::not_found("Workspace owner", &workspace_id.to_string()))
    }

    /// The entitlements of the workspace's Owner.
    pub async fn for_workspace(&self, workspace_id: Uuid) -> Result<Entitlements> {
        self.resolve(&self.owner_of(workspace_id).await?).await
    }

    /// Refused with upgrade required unless the flag is on.
    pub fn require_flag(entitlements: &Entitlements, key: EntitlementKey) -> Result<()> {
        if entitlements.enabled(key) {
            Ok(())
        } else {
            Err(ApiError::upgrade_required(key.as_str(), entitlements.value(key).to_json(), None))
        }
    }

    /// Refused with upgrade required unless one more fits beside `usage`.
    pub fn require_room(entitlements: &Entitlements, key: EntitlementKey, usage: ResourceUsage) -> Result<()> {
        if entitlements.allows_one_more(key, usage.used) {
            Ok(())
        } else {
            Err(ApiError::upgrade_required(key.as_str(), entitlements.value(key).to_json(), Some(usage.used)))
        }
    }

    /// Whether the workspace Owner's plan includes `key`.
    pub async fn require_workspace_flag(&self, workspace_id: Uuid, key: EntitlementKey) -> Result<()> {
        Self::require_flag(&self.for_workspace(workspace_id).await?, key)
    }

    /// The owner's limit for `key`; `None` means unlimited.
    pub async fn limit(&self, owner_id: &str, key: EntitlementKey) -> Result<Option<u64>> {
        Ok(self.resolve(owner_id).await?.limit(key))
    }

    /// The workspace Owner's limit for `key`.
    pub async fn workspace_limit(&self, workspace_id: Uuid, key: EntitlementKey) -> Result<Option<u64>> {
        Ok(self.for_workspace(workspace_id).await?.limit(key))
    }

    /// Refused while the workspace is suspended by its Owner's plan.
    pub async fn require_writable(&self, workspace_id: Uuid) -> Result<()> {
        match self.workspaces.get_by_id(workspace_id).await? {
            Some(w) if w.suspended_by_plan => Err(self.workspace_suspended(workspace_id).await),
            _ => Ok(()),
        }
    }

    /// The error for writing to a workspace its Owner's plan suspended.
    pub async fn workspace_suspended(&self, workspace_id: Uuid) -> ApiError {
        self.suspended_error(workspace_id, EntitlementKey::Workspaces, "This workspace is suspended because its Owner's plan allows fewer workspaces").await
    }

    /// The error for a member whose membership the Owner's plan suspended.
    pub async fn membership_suspended(&self, workspace_id: Uuid) -> ApiError {
        self.suspended_error(workspace_id, EntitlementKey::WorkspaceMembers, "Your membership is suspended because the Owner's plan allows fewer members").await
    }

    async fn suspended_error(&self, workspace_id: Uuid, key: EntitlementKey, message: &str) -> ApiError {
        let result = async {
            let owner = self.owner_of(workspace_id).await?;
            let entitlements = self.resolve(&owner).await?;
            let usage = match key {
                EntitlementKey::WorkspaceMembers => self.plans.member_usage(workspace_id).await?,
                _ => self.plans.workspace_usage(&owner).await?,
            };
            let mut err = ApiError::upgrade_required(key.as_str(), entitlements.value(key).to_json(), Some(usage.used));
            err.message = message.into();
            Ok::<_, ApiError>(err)
        }
        .await;
        result.unwrap_or_else(|e| e)
    }

    pub async fn summary(&self, user_id: &str) -> Result<PlanSummary> {
        let plan = match self.plans.user_plan(user_id).await? {
            Some(up) => up.plan,
            None => self.plans.default_plan().await?,
        };
        let click_usage = self.click_usage(user_id).await;
        let mut usage = BTreeMap::from([
            (EntitlementKey::CustomDomains, self.plans.domain_usage(user_id).await?),
            (EntitlementKey::Workspaces, self.plans.workspace_usage(user_id).await?),
            (EntitlementKey::Routes, self.plans.route_usage(user_id).await?),
        ]);
        if let Some(used) = click_usage.used {
            usage.insert(EntitlementKey::MonthlyClicks, ResourceUsage { used, suspended: 0 });
        }
        Ok(PlanSummary { plan, entitlements: self.resolve(user_id).await?, usage, click_usage })
    }

    /// For any member of the workspace; non-members get not found.
    pub async fn workspace_summary(&self, workspace_id: Uuid, user_id: &str) -> Result<WorkspaceEntitlements> {
        let workspace = self.workspaces.get_by_id(workspace_id).await?;
        let is_member = self.workspaces.user_has_access(workspace_id, user_id).await?;
        let Some(workspace) = workspace else {
            return Err(ApiError::not_found("Workspace", &workspace_id.to_string()));
        };
        if !is_member {
            if self.workspaces.is_membership_suspended(workspace_id, user_id).await? {
                return Err(self.membership_suspended(workspace_id).await);
            }
            return Err(ApiError::not_found("Workspace", &workspace_id.to_string()));
        }
        let owner = self.owner_of(workspace_id).await?;
        Ok(WorkspaceEntitlements {
            workspace_id,
            entitlements: self.resolve(&owner).await?,
            suspended: workspace.suspended_by_plan,
            member_usage: self.plans.member_usage(workspace_id).await?,
            route_usage: self.plans.route_usage(&owner).await?,
            click_usage: self.click_usage(&owner).await,
        })
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::domain::entities::{
        EntitlementGrant, EntitlementValue, ErrorCode,
    };
    use crate::domain::traits::{MockClickCounter, MockPlanRepository, MockWorkspaceRepository, UserPlan};

    /// For services under test that plans should not limit: every user is
    /// on a plan with every key unlimited.
    pub(crate) fn no_entitlements() -> Arc<EntitlementService> {
        let mut plans = MockPlanRepository::new();
        plans.expect_user_plan().returning(|_| {
            let values = EntitlementKey::ALL
                .into_iter()
                .map(|k| (k, match k.kind() {
                    crate::domain::entities::EntitlementKind::Flag => EntitlementValue::Flag(true),
                    crate::domain::entities::EntitlementKind::Limit => EntitlementValue::Limit(None),
                }))
                .collect::<Vec<_>>();
            Ok(Some(UserPlan { plan: plan("unlimited", &values), grants: vec![] }))
        });
        plans.expect_workspace_usage().returning(|_| Ok(Default::default()));
        let mut workspaces = MockWorkspaceRepository::new();
        workspaces.expect_get_owner_user_id().returning(|_| Ok(Some("owner".into())));
        Arc::new(EntitlementService::new(Arc::new(plans), Arc::new(workspaces)))
    }

    fn plan(key: &str, values: &[(EntitlementKey, EntitlementValue)]) -> Plan {
        Plan {
            id: Uuid::new_v4(),
            key: key.into(),
            name: key.into(),
            price: None,
            is_default: key == "free",
            entitlements: values.iter().copied().collect(),
            created_at: Utc::now(),
            updated_at: Utc::now(),
        }
    }

    fn grant(user: &str, key: EntitlementKey, value: EntitlementValue) -> EntitlementGrant {
        EntitlementGrant { user_id: user.into(), key, value, created_by: "admin".into(), created_at: Utc::now() }
    }

    /// "owner" is on pro (conversions, 3 domains), "member" on free (nothing).
    fn plans() -> MockPlanRepository {
        let mut plans = MockPlanRepository::new();
        plans.expect_user_plan().returning(|user| {
            Ok(match user {
                "owner" => Some(UserPlan {
                    plan: plan("pro", &[
                        (EntitlementKey::Conversions, EntitlementValue::Flag(true)),
                        (EntitlementKey::CustomDomains, EntitlementValue::Limit(Some(3))),
                    ]),
                    grants: vec![],
                }),
                "granted" => Some(UserPlan {
                    plan: plan("pro", &[(EntitlementKey::CustomDomains, EntitlementValue::Limit(Some(3)))]),
                    grants: vec![grant("granted", EntitlementKey::CustomDomains, EntitlementValue::Limit(Some(10)))],
                }),
                "member" => Some(UserPlan { plan: plan("free", &[]), grants: vec![] }),
                _ => None,
            })
        });
        plans.expect_default_plan().returning(|| Ok(plan("free", &[(EntitlementKey::Workspaces, EntitlementValue::Limit(Some(1)))])));
        plans
    }

    fn service(plans: MockPlanRepository) -> EntitlementService {
        let mut workspaces = MockWorkspaceRepository::new();
        workspaces.expect_get_owner_user_id().returning(|_| Ok(Some("owner".into())));
        EntitlementService::new(Arc::new(plans), Arc::new(workspaces))
    }

    #[tokio::test]
    async fn grant_overrides_plan() {
        let e = service(plans()).resolve("granted").await.unwrap();
        assert_eq!(e.limit(EntitlementKey::CustomDomains), Some(10));
    }

    #[tokio::test]
    async fn unknown_user_gets_default_plan() {
        let e = service(plans()).resolve("new-user").await.unwrap();
        assert_eq!(e.plan_key, "free");
        assert_eq!(e.limit(EntitlementKey::Workspaces), Some(1));
    }

    #[tokio::test]
    async fn workspace_uses_owner_not_member() {
        // The member's own plan lacks conversions; the Owner's has them.
        let svc = service(plans());
        assert!(!svc.resolve("member").await.unwrap().enabled(EntitlementKey::Conversions));
        svc.require_workspace_flag(Uuid::new_v4(), EntitlementKey::Conversions).await.unwrap();
    }

    #[tokio::test]
    async fn missing_flag_is_upgrade_required() {
        let mut plans = plans();
        plans.checkpoint();
        plans.expect_user_plan().returning(|_| Ok(Some(UserPlan { plan: plan("free", &[]), grants: vec![] })));
        let err = service(plans).require_workspace_flag(Uuid::new_v4(), EntitlementKey::Conversions).await.unwrap_err();
        assert_eq!(err.code, ErrorCode::UpgradeRequired);
        assert_eq!(err.entitlement.unwrap().key, "conversions");
    }

    // --- monthly clicks ---

    fn at(y: i32, m: u32, d: u32) -> DateTime<Utc> {
        Utc.with_ymd_and_hms(y, m, d, 13, 30, 0).unwrap()
    }

    #[test]
    fn click_month_starts_on_the_first_and_resets_next_month() {
        let day = |y, m, d| NaiveDate::from_ymd_opt(y, m, d).unwrap();
        assert_eq!(click_month(at(2026, 12, 3)), (day(2026, 12, 1), Utc.with_ymd_and_hms(2027, 1, 1, 0, 0, 0).unwrap()));
        assert_eq!(click_month(at(2026, 3, 1)), (day(2026, 3, 1), Utc.with_ymd_and_hms(2026, 4, 1, 0, 0, 0).unwrap()));
    }

    /// Owner on a plan with `monthly_clicks` = `limit`, `clicks` counted.
    fn click_service(limit: Option<u64>, clicks: MockClickCounter) -> EntitlementService {
        let mut plans = MockPlanRepository::new();
        plans.expect_user_plan().returning(move |_| {
            Ok(Some(UserPlan {
                plan: plan("free", &[(EntitlementKey::MonthlyClicks, EntitlementValue::Limit(limit))]),
                grants: vec![],
            }))
        });
        let mut workspaces = MockWorkspaceRepository::new();
        workspaces.expect_get_owner_user_id().returning(|_| Ok(Some("owner".into())));
        EntitlementService::new(Arc::new(plans), Arc::new(workspaces)).with_clicks(Arc::new(clicks))
    }

    fn counting(result: fn() -> Result<u64>) -> MockClickCounter {
        let mut clicks = MockClickCounter::new();
        clicks.expect_clicks_between().returning(move |_, _, _| result());
        clicks
    }

    #[tokio::test]
    async fn click_usage_counts_from_the_first_of_the_month_to_today() {
        let mut clicks = MockClickCounter::new();
        clicks
            .expect_clicks_between()
            .withf(|owner, from, to| {
                owner == "owner"
                    && *from == NaiveDate::from_ymd_opt(2026, 3, 1).unwrap()
                    && *to == NaiveDate::from_ymd_opt(2026, 3, 1).unwrap()
            })
            .times(1)
            .returning(|_, _, _| Ok(7_200));
        let svc = click_service(Some(10_000), clicks);
        let usage = svc.click_usage_at("owner", at(2026, 3, 1)).await;
        assert_eq!(usage.used, Some(7_200));
        assert_eq!(usage.resets_at, Utc.with_ymd_and_hms(2026, 4, 1, 0, 0, 0).unwrap());
        let json = serde_json::to_value(usage).unwrap();
        assert_eq!(json["used"], 7_200);
        assert!(json["resets_at"].as_str().unwrap().starts_with("2026-04-01T00:00:00"));
    }

    #[tokio::test]
    async fn click_usage_is_cached_per_owner_and_month() {
        let mut clicks = MockClickCounter::new();
        clicks.expect_clicks_between().times(3).returning(|_, _, _| Ok(5));
        let svc = click_service(None, clicks);
        svc.click_usage_at("owner", at(2026, 3, 2)).await;
        svc.click_usage_at("owner", at(2026, 3, 5)).await; // cached
        svc.click_usage_at("other", at(2026, 3, 5)).await;
        svc.click_usage_at("owner", at(2026, 4, 1)).await; // a new month is never served stale
    }

    #[tokio::test]
    async fn click_usage_is_unknown_when_the_store_fails() {
        let svc = click_service(Some(10), counting(|| Err(ApiError::external_service("down"))));
        assert_eq!(svc.click_usage("owner").await.used, None);
        svc.require_analytics("owner").await.unwrap();
        let svc = EntitlementService::new(Arc::new(MockPlanRepository::new()), Arc::new(MockWorkspaceRepository::new()));
        assert_eq!(svc.click_usage("owner").await.used, None, "no counter configured");
    }

    #[tokio::test]
    async fn analytics_refused_only_when_clicks_exceed_the_limit() {
        click_service(Some(10_000), counting(|| Ok(9_999))).require_analytics("owner").await.unwrap();
        click_service(Some(10_000), counting(|| Ok(10_000))).require_analytics("owner").await.unwrap();
        click_service(None, counting(|| Ok(u64::MAX))).require_analytics("owner").await.unwrap();

        let err = click_service(Some(10_000), counting(|| Ok(12_000)))
            .require_workspace_analytics(Uuid::new_v4())
            .await
            .unwrap_err();
        assert_eq!(err.code, ErrorCode::UpgradeRequired);
        let denial = err.entitlement.unwrap();
        assert_eq!(denial.key, "monthly_clicks");
        assert_eq!(denial.value, serde_json::json!(10_000));
        assert_eq!(denial.usage, Some(12_000));
    }

    #[tokio::test]
    async fn limits_come_from_the_workspace_owner() {
        let svc = service(plans());
        assert_eq!(svc.workspace_limit(Uuid::new_v4(), EntitlementKey::CustomDomains).await.unwrap(), Some(3));
        assert_eq!(svc.limit("member", EntitlementKey::CustomDomains).await.unwrap(), Some(0));
    }
}
