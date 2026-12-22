//! Reads and writes across all tenants, for system admins only.
//!
//! Kept apart from the tenant-scoped repositories so that no tenant query can
//! lose its workspace filter by sharing code with these.

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use salvo::oapi::ToSchema;
use serde::Serialize;
use uuid::Uuid;

use crate::domain::entities::{Actor, ApiError, AuditEntry, Findings, Result, RouteSafety};

/// One page of a list, and where the next one starts.
#[derive(Debug, Clone, PartialEq, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct Page<T> {
    pub items: Vec<T>,
    /// Pass back as `cursor` for the next page; absent on the last page.
    pub next_cursor: Option<String>,
}

/// A position in a list ordered by time, newest first, then by id: a UUID,
/// or the sign-in id of a user.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cursor<Id = Uuid> {
    pub at: DateTime<Utc>,
    pub id: Id,
}

impl<Id: std::fmt::Display + std::str::FromStr> Cursor<Id> {
    pub fn encode(&self) -> String {
        format!("{}_{}", self.at.timestamp_micros(), self.id)
    }

    pub fn parse(value: &str) -> Result<Self> {
        let invalid = || ApiError::validation("Invalid cursor");
        let (micros, id) = value.split_once('_').ok_or_else(invalid)?;
        let at = DateTime::from_timestamp_micros(micros.parse().map_err(|_| invalid())?).ok_or_else(invalid)?;
        if id.is_empty() {
            return Err(invalid());
        }
        Ok(Self { at, id: id.parse().map_err(|_| invalid())? })
    }
}

/// Whether a route is served, and if not, why. Precedence as the router
/// gets it: `admin` (the route or its Owner blocked by a system admin), then
/// `plan`, then `safety`. A route with several blocks counts once.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, serde::Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum EffectiveStatus {
    Active,
    Safety,
    Admin,
    Plan,
}

impl EffectiveStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::Safety => "safety",
            Self::Admin => "admin",
            Self::Plan => "plan",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        [Self::Active, Self::Safety, Self::Admin, Self::Plan].into_iter().find(|s| s.as_str() == value)
    }
}

/// Users on one plan.
#[derive(Debug, Clone, PartialEq, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct PlanUsers {
    pub plan_id: Uuid,
    pub key: String,
    pub name: String,
    pub users: i64,
}

/// Main routes (variants are not counted) by effective status.
#[derive(Debug, Clone, Default, PartialEq, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct RouteCounts {
    pub total: i64,
    pub active: i64,
    pub safety: i64,
    pub admin: i64,
    pub plan: i64,
}

/// The state of the whole service.
#[derive(Debug, Clone, PartialEq, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct Overview {
    pub users: i64,
    pub blocked_users: i64,
    /// Every plan, with the users on it; most users first.
    pub users_by_plan: Vec<PlanUsers>,
    pub workspaces: i64,
    pub domains: i64,
    pub routes: RouteCounts,
    /// Safety blocks no administrator has decided on (see `reviews`).
    pub waiting_for_review: i64,
    pub generated_at: DateTime<Utc>,
}

/// A grant in the users list; who made it and when are on the user's plan.
#[derive(Debug, Clone, PartialEq, Serialize, ToSchema)]
pub struct AdminGrant {
    /// An entitlement key, such as `routes`.
    pub key: String,
    /// true or false for a feature; a count, or null for unlimited, for a limit.
    pub value: serde_json::Value,
}

/// A user as admins see them.
#[derive(Debug, Clone, PartialEq, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct AdminUser {
    pub id: String,
    pub email: String,
    pub name: Option<String>,
    pub plan_id: Uuid,
    pub plan_key: String,
    pub plan_name: String,
    /// Overrides of the plan's values, by key.
    pub grants: Vec<AdminGrant>,
    pub created_at: DateTime<Utc>,
    /// Has the realm role `admin` (as of their last request).
    pub is_admin: bool,
    pub blocked_at: Option<DateTime<Utc>>,
    pub blocked_reason: Option<String>,
    pub blocked_by: Option<String>,
    /// Email of the administrator who blocked them, if still a user.
    pub blocked_by_email: Option<String>,
    /// Workspaces they are the Owner of.
    pub owned_workspaces: i64,
    /// Main routes in those workspaces, plus theirs without a workspace.
    pub routes: i64,
}

/// A workspace a user owns.
#[derive(Debug, Clone, PartialEq, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct OwnedWorkspace {
    pub id: Uuid,
    pub name: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub members: i64,
    pub routes: i64,
}

/// A user with the workspaces they own. Plan, grants and effective
/// entitlements are at `admin/users/{id}/plan`.
#[derive(Debug, Clone, PartialEq, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct AdminUserDetail {
    #[serde(flatten)]
    pub user: AdminUser,
    pub workspaces: Vec<OwnedWorkspace>,
}

/// Filters of the users list, newest first.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct UserFilters {
    /// Part of the email or name, any case.
    pub q: Option<String>,
    pub plan_id: Option<Uuid>,
    pub blocked: Option<bool>,
    pub cursor: Option<Cursor<String>>,
    pub limit: i64,
}

/// A main route as admins see it, from any workspace.
#[derive(Debug, Clone, PartialEq, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct AdminRoute {
    pub id: Uuid,
    pub link: String,
    pub dest: Option<String>,
    pub domain_id: Option<Uuid>,
    pub domain: Option<String>,
    pub status: EffectiveStatus,
    /// Blocked by a safety check, whatever else stops the route.
    pub safety_blocked: bool,
    /// The safety check's threat type, such as `MALWARE`, while its block
    /// stands; may be absent even then.
    pub threat: Option<String>,
    /// The evidence for the safety block, or for allowing the route anyway.
    /// Absent without either.
    pub safety: Option<RouteSafety>,
    /// The route or its domain is suspended by plan, whatever else stops it.
    pub plan_suspended: bool,
    pub admin_blocked_at: Option<DateTime<Utc>>,
    pub admin_block_reason: Option<String>,
    pub admin_blocked_by: Option<String>,
    /// Email of the administrator who blocked it, if still a user.
    pub admin_blocked_by_email: Option<String>,
    /// The Owner of its workspace is blocked.
    pub owner_blocked: bool,
    pub workspace_id: Option<String>,
    pub workspace: Option<String>,
    /// The Owner of its workspace, or its creator without a workspace.
    pub owner_id: Option<String>,
    pub owner_email: Option<String>,
    pub created_at: DateTime<Utc>,
}

/// A domain to filter by.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DomainFilter {
    Id(Uuid),
    /// The whole name, any case.
    Name(String),
}

impl DomainFilter {
    pub fn parse(value: &str) -> Self {
        value.parse().map(Self::Id).unwrap_or_else(|_| Self::Name(value.to_string()))
    }
}

/// Filters of the routes list, newest first.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RouteFiltersAdmin {
    pub status: Option<EffectiveStatus>,
    /// The safety check's threat type, such as `MALWARE`.
    pub threat: Option<String>,
    /// Routes this user owns (see `AdminRoute::owner_id`).
    pub owner_id: Option<String>,
    pub domain: Option<DomainFilter>,
    pub workspace_id: Option<Uuid>,
    /// Routes an administrator allowed although they are flagged, or the others.
    pub allowed: Option<bool>,
    /// Part of the short URL or the destination, any case.
    pub q: Option<String>,
    pub cursor: Option<Cursor>,
    pub limit: i64,
}

/// The result of a domain's last DNS check. Shared domains are trusted by
/// configuration and never checked, so they are not `verified` here.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum DnsStatus {
    Verified,
    Failed,
    Pending,
    Shared,
}

impl DnsStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Verified => "verified",
            Self::Failed => "failed",
            Self::Pending => "pending",
            Self::Shared => "shared",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        [Self::Verified, Self::Failed, Self::Pending, Self::Shared].into_iter().find(|s| s.as_str() == value)
    }
}

/// A domain as admins see it.
#[derive(Debug, Clone, PartialEq, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct AdminDomain {
    pub id: Uuid,
    pub name: String,
    pub dns_status: DnsStatus,
    /// Why, such as `txt_record_mismatch`; absent for a shared domain.
    pub dns_reason: Option<String>,
    pub last_check_at: Option<DateTime<Utc>>,
    /// When the next check is due, if known. In the past if it is late.
    pub next_check_at: Option<DateTime<Utc>>,
    pub plan_suspended: bool,
    /// Absent for a shared domain.
    pub owner_id: Option<String>,
    pub owner_email: Option<String>,
    pub owner_blocked: bool,
    /// Main routes on it, of any workspace.
    pub routes: i64,
    pub created_at: DateTime<Utc>,
}

/// Filters of the domains list, newest first.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct DomainFiltersAdmin {
    /// Part of the name or the owner's email, any case.
    pub q: Option<String>,
    pub dns_status: Option<DnsStatus>,
    pub suspended: Option<bool>,
    pub owner_id: Option<String>,
    pub cursor: Option<Cursor>,
    pub limit: i64,
}

/// A workspace as admins see it.
#[derive(Debug, Clone, PartialEq, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct AdminWorkspace {
    pub id: Uuid,
    pub name: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub owner_id: Option<String>,
    pub owner_email: Option<String>,
    pub owner_blocked: bool,
    /// Members, the Owner included.
    pub members: i64,
    /// Main routes in it.
    pub routes: i64,
    pub plan_suspended: bool,
    pub created_at: DateTime<Utc>,
}

/// Filters of the workspaces list, newest first.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct WorkspaceFilters {
    /// Part of the name or the owner's email, any case.
    pub q: Option<String>,
    pub suspended: Option<bool>,
    pub owner_id: Option<String>,
    pub cursor: Option<Cursor>,
    pub limit: i64,
}

/// A member of a workspace.
#[derive(Debug, Clone, PartialEq, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct AdminMember {
    pub user_id: String,
    /// Absent if they are no longer a user.
    pub email: Option<String>,
    pub name: Option<String>,
    pub role: String,
    pub joined_at: DateTime<Utc>,
    pub plan_suspended: bool,
}

/// An invitation that can still be accepted. Never with its token.
#[derive(Debug, Clone, PartialEq, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct AdminInvitation {
    pub id: Uuid,
    pub email: String,
    pub role: String,
    pub invited_by: String,
    /// Email of the sender, if still a user.
    pub invited_by_email: Option<String>,
    pub created_at: DateTime<Utc>,
    pub expires_at: DateTime<Utc>,
}

/// Filters of the audit log. Entries come newest first.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct AuditFilters {
    pub actor_id: Option<String>,
    pub action: Option<String>,
    pub target_type: Option<String>,
    pub target_id: Option<String>,
    pub from: Option<DateTime<Utc>>,
    pub to: Option<DateTime<Utc>>,
    pub cursor: Option<Cursor>,
    pub limit: i64,
}

#[cfg_attr(any(test, feature = "mocks"), mockall::automock)]
#[async_trait]
pub trait AdminRepository: Send + Sync {
    /// Audit entries matching `filters`, newest first.
    async fn audit(&self, filters: AuditFilters) -> Result<Page<AuditEntry>>;

    /// Users, workspaces, domains and routes across the service.
    async fn overview(&self) -> Result<Overview>;

    /// Users matching `filters`, newest first.
    async fn users(&self, filters: UserFilters) -> Result<Page<AdminUser>>;

    /// One user with the workspaces they own; `None` if unknown.
    async fn user(&self, user_id: &str) -> Result<Option<AdminUserDetail>>;

    /// Main routes of every workspace matching `filters`, newest first.
    async fn routes(&self, filters: RouteFiltersAdmin) -> Result<Page<AdminRoute>>;

    /// One main route; `None` if unknown or a variant.
    async fn route(&self, route_id: Uuid) -> Result<Option<AdminRoute>>;

    /// Domains matching `filters`, newest first.
    async fn domains(&self, filters: DomainFiltersAdmin) -> Result<Page<AdminDomain>>;

    /// One domain with the TXT value that proves its ownership (none for a
    /// shared domain); `None` if unknown.
    async fn domain(&self, domain_id: Uuid) -> Result<Option<(AdminDomain, Option<String>)>>;

    /// Workspaces matching `filters`, newest first.
    async fn workspaces(&self, filters: WorkspaceFilters) -> Result<Page<AdminWorkspace>>;

    /// One workspace; `None` if unknown.
    async fn workspace(&self, workspace_id: Uuid) -> Result<Option<AdminWorkspace>>;

    /// A workspace's members, longest-standing first. `NotFound` for an
    /// unknown workspace.
    async fn members(&self, workspace_id: Uuid, cursor: Option<Cursor>, limit: i64) -> Result<Page<AdminMember>>;

    /// A workspace's invitations that can still be accepted, newest first.
    /// `NotFound` for an unknown workspace.
    async fn invitations(&self, workspace_id: Uuid, cursor: Option<Cursor>, limit: i64) -> Result<Page<AdminInvitation>>;

    /// Block a main route (and with it its variants) for `by.reason`, which
    /// is required. Kept apart from the route's own status, so a safety check
    /// or a plan restore cannot lift it. Ends an approval of its flagged
    /// destinations. Recorded in the audit log and queued
    /// for the router in the same transaction. `NotFound` for an unknown id
    /// or a variant's id.
    async fn block_route(&self, route_id: Uuid, by: &Actor) -> Result<()>;

    /// Lift an administrator's block and any safety block of a main route;
    /// a plan suspension stays. With a safety block, `reviewed` is required:
    /// the findings the administrator was shown (none if the last check found
    /// nothing), which later checks no longer block this route for.
    /// `Conflict` if they are not the current ones, or if the safety block
    /// they are about is gone. Otherwise as `block_route`.
    async fn unblock_route(&self, route_id: Uuid, reviewed: Option<Findings>, by: &Actor) -> Result<()>;

    /// Decide that a safety block stays, so the route leaves the queue until a
    /// check finds something not in `reviewed`, or nothing any more.
    /// `Conflict` as for `unblock_route`. Otherwise as `block_route`.
    async fn keep_blocked(&self, route_id: Uuid, reviewed: Findings, by: &Actor) -> Result<()>;

    /// Main routes whose safety block waits for a decision, longest first.
    /// Without those an administrator stopped, by route or by Owner.
    async fn reviews(&self, cursor: Option<Cursor>, limit: i64) -> Result<Page<AdminRoute>>;

    /// Block a user for `by.reason`, which is required: the API refuses
    /// them, and the routes of every workspace they own are served blocked.
    /// Refused (403) for a system admin and for `by` themselves. Recorded in
    /// the audit log, and the routes queued for the router, in the same
    /// transaction. `NotFound` for an unknown user.
    async fn block_user(&self, user_id: &str, by: &Actor) -> Result<()>;

    /// Lift a user's block; their routes are served by their own status
    /// again. Otherwise as `block_user`.
    async fn unblock_user(&self, user_id: &str, by: &Actor) -> Result<()>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cursors_round_trip_and_reject_garbage() {
        let cursor = Cursor { at: DateTime::from_timestamp_micros(1_700_000_000_123_456).unwrap(), id: Uuid::new_v4() };
        assert_eq!(Cursor::parse(&cursor.encode()).unwrap(), cursor);
        for bad in ["", "123", "abc_def", "1_not-a-uuid"] {
            assert!(Cursor::<Uuid>::parse(bad).is_err(), "{bad}");
        }
        // User ids are any text, underscores included.
        let user = Cursor { at: cursor.at, id: "user_with_underscores".to_string() };
        assert_eq!(Cursor::<String>::parse(&user.encode()).unwrap(), user);
        assert!(Cursor::<String>::parse("1_").is_err());
    }

    #[test]
    fn effective_statuses_round_trip() {
        for s in [EffectiveStatus::Active, EffectiveStatus::Safety, EffectiveStatus::Admin, EffectiveStatus::Plan] {
            assert_eq!(EffectiveStatus::parse(s.as_str()), Some(s));
            assert_eq!(serde_json::to_value(s).unwrap(), s.as_str());
        }
        assert_eq!(EffectiveStatus::parse("blocked"), None);
    }
}
