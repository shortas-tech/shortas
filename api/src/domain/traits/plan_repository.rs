//! Plan, plan assignment and grant repository trait.

use std::collections::BTreeMap;

use async_trait::async_trait;
use uuid::Uuid;

use crate::domain::entities::{
    Actor, EntitlementGrant, EntitlementKey, EntitlementValue, Entitlements, Plan, PlanPrice, ResourceUsage, Result,
};

/// What an admin submits to create or replace a plan.
#[derive(Debug, Clone, PartialEq)]
pub struct PlanInput {
    pub key: String,
    pub name: String,
    pub price: Option<PlanPrice>,
    pub is_default: bool,
    pub entitlements: BTreeMap<EntitlementKey, EntitlementValue>,
}

/// Resources an owner can have more of than their plan allows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SuspendableKind {
    Domain,
    Workspace,
    Membership,
    Route,
}

/// What one reconcile changed.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SuspensionChanges {
    /// Domains whose suspension flipped; their routes are queued to re-send.
    pub domains: Vec<Uuid>,
    pub workspaces: Vec<Uuid>,
    pub memberships: Vec<Uuid>,
    pub conversions: Vec<Uuid>,
    /// Routes whose suspension flipped; each is queued to re-send.
    pub routes: Vec<Uuid>,
}

impl SuspensionChanges {
    pub fn is_empty(&self) -> bool {
        self.domains.is_empty()
            && self.workspaces.is_empty()
            && self.memberships.is_empty()
            && self.conversions.is_empty()
            && self.routes.is_empty()
    }
}

/// A user's plan with their grants.
#[derive(Debug, Clone)]
pub struct UserPlan {
    pub plan: Plan,
    pub grants: Vec<EntitlementGrant>,
}

/// Every write that can change someone's entitlements queues a
/// `ReconcileEntitlements` message for each affected user in the same
/// transaction, so suspensions always catch up.
///
/// The writes below are made by a system admin (`actor`): each records an
/// audit entry with the values before and after, in the same transaction.
#[cfg_attr(any(test, feature = "mocks"), mockall::automock)]
#[async_trait]
pub trait PlanRepository: Send + Sync {
    async fn list(&self) -> Result<Vec<Plan>>;

    async fn get(&self, id: Uuid) -> Result<Option<Plan>>;

    /// Making a plan the default unsets the previous default.
    async fn create(&self, input: &PlanInput, actor: &Actor) -> Result<Plan>;

    /// Replaces the plan's fields and values. A plan cannot stop being the
    /// default except by making another plan the default.
    async fn update(&self, id: Uuid, input: &PlanInput, actor: &Actor) -> Result<Plan>;

    /// Refused (conflict) for the default plan and for plans users are on.
    async fn delete(&self, id: Uuid, actor: &Actor) -> Result<()>;

    /// `None` when the user is unknown.
    async fn user_plan(&self, user_id: &str) -> Result<Option<UserPlan>>;

    async fn set_user_plan(&self, user_id: &str, plan_id: Uuid, actor: &Actor) -> Result<()>;

    /// The grant is recorded as made by `actor`.
    async fn set_grant(
        &self,
        user_id: &str,
        key: EntitlementKey,
        value: EntitlementValue,
        actor: &Actor,
    ) -> Result<EntitlementGrant>;

    /// Returns whether a grant existed.
    async fn delete_grant(&self, user_id: &str, key: EntitlementKey, actor: &Actor) -> Result<bool>;

    /// The default plan.
    async fn default_plan(&self) -> Result<Plan>;

    /// Custom domains the user owns; shared domains do not count.
    async fn domain_usage(&self, owner_id: &str) -> Result<ResourceUsage>;

    /// Workspaces the user owns, besides their personal workspace.
    async fn workspace_usage(&self, owner_id: &str) -> Result<ResourceUsage>;

    /// Routes in the workspaces the user owns (variants do not count).
    async fn route_usage(&self, owner_id: &str) -> Result<ResourceUsage>;

    /// Members other than the Owner plus live pending invitations.
    /// `suspended` counts suspended memberships.
    async fn member_usage(&self, workspace_id: Uuid) -> Result<ResourceUsage>;

    /// Suspends what exceeds `entitlements` and restores what fits, keeping
    /// the lowest `plan_order` active. Changed domains get their routes
    /// queued to re-send and changed conversions their definition, in the
    /// same transaction. Idempotent.
    async fn apply_suspensions(&self, owner_id: &str, entitlements: &Entitlements) -> Result<SuspensionChanges>;

    /// Makes plan-suspended `suspended_id` take the place of active
    /// `active_id` (same kind, both the owner's) by exchanging their order.
    /// The caller reconciles afterwards.
    async fn swap(&self, owner_id: &str, kind: SuspendableKind, suspended_id: Uuid, active_id: Uuid) -> Result<()>;

    /// The membership row id of a user in a workspace, suspended or not.
    async fn membership_id(&self, workspace_id: Uuid, user_id: &str) -> Result<Option<Uuid>>;
}
