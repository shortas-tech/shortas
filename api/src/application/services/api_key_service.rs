//! API keys: who may create, see, rotate and revoke them, and whether one
//! may be used now.

use std::sync::Arc;

use chrono::Utc;
use tracing::warn;
use uuid::Uuid;

use super::{BlockedUsers, EntitlementService, Terms};
use crate::domain::entities::{
    api_key_id, ApiError, ApiKey, EntitlementKey, ErrorCode, NewApiKey, OptionExt, Result, UserWorkspace,
};
use crate::domain::traits::{ApiKeyRepository, ListedApiKey, WorkspaceRepository};

pub struct ApiKeyService {
    keys: Arc<dyn ApiKeyRepository>,
    workspaces: Arc<dyn WorkspaceRepository>,
    entitlements: Arc<EntitlementService>,
    blocked: Arc<BlockedUsers>,
    terms: Arc<Terms>,
    dashboard_url: String,
}

impl ApiKeyService {
    pub fn new(
        keys: Arc<dyn ApiKeyRepository>,
        workspaces: Arc<dyn WorkspaceRepository>,
        entitlements: Arc<EntitlementService>,
        blocked: Arc<BlockedUsers>,
        terms: Arc<Terms>,
        dashboard_url: String,
    ) -> Self {
        Self { keys, workspaces, entitlements, blocked, terms, dashboard_url }
    }

    /// Creates a key and returns it with the full key, shown only now.
    pub async fn create(&self, workspace_id: Uuid, user_id: &str, new: NewApiKey) -> Result<(ApiKey, String)> {
        let member = self.member(workspace_id, user_id).await?;
        self.entitlements.require_workspace_flag(workspace_id, EntitlementKey::Api).await?;
        if new.can_write && !member.is_admin() {
            return Err(ApiError::new(
                ErrorCode::Forbidden,
                "Members can only create read-only keys. An Admin or the Owner can create one that writes.",
            ));
        }
        let (key, full) = ApiKey::create(workspace_id, user_id, new, Utc::now())?;
        self.keys.create(&key).await?;
        Ok((key, full))
    }

    /// The workspace's keys for its Owner and Admins, their own for Members.
    pub async fn list(&self, workspace_id: Uuid, user_id: &str) -> Result<Vec<ListedApiKey>> {
        let member = self.member(workspace_id, user_id).await?;
        self.keys.list(workspace_id, (!member.is_admin()).then_some(user_id)).await
    }

    /// Issues a new secret, for the key's creator only, since it is shown.
    pub async fn rotate(&self, workspace_id: Uuid, id: &str, user_id: &str, overlap: bool) -> Result<(ApiKey, String)> {
        let mut key = self.visible(workspace_id, id, user_id).await?;
        if key.user_id != user_id {
            return Err(ApiError::new(ErrorCode::Forbidden, "Only the person who created a key can rotate it"));
        }
        self.entitlements.require_workspace_flag(workspace_id, EntitlementKey::Api).await?;
        let old_hash = key.secret_hash.clone();
        let full = key.rotate(overlap, Utc::now())?;
        if !self.keys.save_rotation(&key, &old_hash).await? {
            return Err(ApiError::conflict("The key was rotated or revoked at the same moment. Reload and try again."));
        }
        Ok((key, full))
    }

    pub async fn revoke(&self, workspace_id: Uuid, id: &str, user_id: &str) -> Result<()> {
        let key = self.visible(workspace_id, id, user_id).await?;
        self.keys.delete(&key.id).await
    }

    /// The key behind `presented`, if it may be used now. Every reason that
    /// lies in the key itself gives the same answer.
    pub async fn authenticate(&self, presented: &str) -> Result<ApiKey> {
        let invalid = || ApiError::new(ErrorCode::ApiKeyInvalid, "The API key is missing, wrong, expired or revoked");
        let id = api_key_id(presented).ok_or_else(invalid)?;
        let now = Utc::now();
        let key = self.keys.get(id).await?.filter(|k| k.accepts(presented, now)).ok_or_else(invalid)?;
        if self.blocked.is_blocked(&key.user_id).await {
            return Err(ApiError::account_suspended());
        }
        if self.terms.is_required(&key.user_id).await {
            return Err(ApiError::terms_not_accepted(&self.dashboard_url));
        }
        if self.workspaces.get_membership(key.workspace_id, &key.user_id).await?.is_none() {
            return Err(if self.workspaces.is_membership_suspended(key.workspace_id, &key.user_id).await? {
                self.entitlements.membership_suspended(key.workspace_id).await
            } else {
                invalid()
            });
        }
        self.entitlements.require_workspace_flag(key.workspace_id, EntitlementKey::Api).await?;
        if let Err(e) = self.keys.touch(&key.id, now).await {
            warn!(api_key = %key.id, error = %e, "Could not note the use of an API key");
        }
        Ok(key)
    }

    async fn member(&self, workspace_id: Uuid, user_id: &str) -> Result<UserWorkspace> {
        self.workspaces
            .get_membership(workspace_id, user_id)
            .await?
            .ok_or_not_found("Workspace", &workspace_id.to_string())
    }

    /// A key the user can see in the list; any other is not found.
    async fn visible(&self, workspace_id: Uuid, id: &str, user_id: &str) -> Result<ApiKey> {
        let member = self.member(workspace_id, user_id).await?;
        self.keys
            .get(id)
            .await?
            .filter(|k| k.workspace_id == workspace_id && (member.is_admin() || k.user_id == user_id))
            .ok_or_not_found("API key", id)
    }
}
