//! Workspace repository trait.

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use uuid::Uuid;

use crate::domain::entities::{Result, UserWorkspace, Workspace};

/// Denormalized workspace counters (`workspace_stats` table). Maintained
/// incrementally by the write paths that change them (route/member
/// create/update/delete) rather than computed here - this is just the read
/// side, an O(1) lookup instead of scanning/joining `routes`.
#[derive(Debug, Clone)]
pub struct WorkspaceStats {
    pub workspace_id: Uuid,
    pub route_count: i64,
    pub active_route_count: i64,
    pub blocked_route_count: i64,
    pub member_count: i64,
    pub updated_at: Option<DateTime<Utc>>,
}

/// Workspace repository trait for database operations.
#[cfg_attr(any(test, feature = "mocks"), mockall::automock)]
#[async_trait]
pub trait WorkspaceRepository: Send + Sync {
    /// Get workspace by ID.
    async fn get_by_id(&self, id: Uuid) -> Result<Option<Workspace>>;

    /// List workspaces for a user.
    async fn list_by_user(&self, user_id: &str) -> Result<Vec<Workspace>>;

    /// Create a new workspace.
    async fn create(&self, workspace: &Workspace) -> Result<Workspace>;

    /// Update an existing workspace.
    async fn update(&self, workspace: &Workspace) -> Result<Workspace>;

    /// Delete a workspace by ID.
    async fn delete(&self, id: Uuid) -> Result<()>;

    /// Create a workspace with `owner_id` as its Owner, refused with upgrade
    /// required when the owner already owns `limit` (`None`: unlimited)
    /// workspaces besides their personal one.
    async fn create_owned(&self, workspace: &Workspace, owner_id: &str, limit: Option<u64>) -> Result<Workspace>;

    /// Get user's system workspace (auto-created).
    async fn get_system_workspace(&self, user_id: &str) -> Result<Option<Workspace>>;

    /// Create system workspace for user.
    async fn create_system_workspace(&self, user_id: &str) -> Result<Workspace>;

    /// Add a non-Owner member, refused with upgrade required when members
    /// plus pending invitations already reach `limit` (`None`: unlimited).
    /// `accepting` is the invitation this membership comes from, if any.
    async fn add_member_limited(
        &self,
        membership: &UserWorkspace,
        limit: Option<u64>,
        accepting: Option<Uuid>,
    ) -> Result<UserWorkspace>;

    /// Add user to workspace.
    async fn add_member(&self, membership: &UserWorkspace) -> Result<UserWorkspace>;

    /// Remove user from workspace, with their API keys for it.
    async fn remove_member(&self, workspace_id: Uuid, user_id: &str) -> Result<()>;

    /// Get user's membership in workspace.
    async fn get_membership(
        &self,
        workspace_id: Uuid,
        user_id: &str,
    ) -> Result<Option<UserWorkspace>>;

    /// List workspace members.
    async fn list_members(&self, workspace_id: Uuid) -> Result<Vec<UserWorkspace>>;

    /// Update member role.
    async fn update_member_role(
        &self,
        workspace_id: Uuid,
        user_id: &str,
        role: &str,
    ) -> Result<()>;

    /// Check if user has access to workspace.
    async fn user_has_access(&self, workspace_id: Uuid, user_id: &str) -> Result<bool>;

    /// Whether the user's membership exists but is suspended by the Owner's
    /// plan. Suspended memberships grant no access: `get_membership` and
    /// `user_has_access` leave them out.
    async fn is_membership_suspended(&self, workspace_id: Uuid, user_id: &str) -> Result<bool>;

    /// Get the user ID of the workspace's owner, if any.
    async fn get_owner_user_id(&self, workspace_id: Uuid) -> Result<Option<String>>;

    /// List all of a user's memberships (one row per workspace they belong
    /// to), for attaching `user_role` to a workspace list without an N+1
    /// per-workspace members fetch.
    async fn list_memberships_by_user(&self, user_id: &str) -> Result<Vec<UserWorkspace>>;

    /// Get the workspace's denormalized counters.
    async fn get_stats(&self, workspace_id: Uuid) -> Result<Option<WorkspaceStats>>;
}
