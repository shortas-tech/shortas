//! The record of changes made by system admins.

use chrono::{DateTime, Utc};
use salvo::oapi::ToSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use uuid::Uuid;

use super::{ApiError, Result};

/// The system admin making a change, and why.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Actor {
    pub id: String,
    pub email: Option<String>,
    /// Required for blocks, unblocks and kept blocks; optional elsewhere.
    pub reason: Option<String>,
}

impl Actor {
    pub fn new(id: impl Into<String>, email: Option<String>) -> Self {
        Self { id: id.into(), email, reason: None }
    }

    /// The same admin with a reason: 1-500 characters once trimmed.
    pub fn with_reason(mut self, reason: &str) -> Result<Self> {
        let reason = reason.trim();
        if reason.is_empty() || reason.chars().count() > 500 {
            return Err(ApiError::validation("A reason of 1-500 characters is required"));
        }
        self.reason = Some(reason.to_string());
        Ok(self)
    }
}

/// What kind of thing an audit entry is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuditTarget {
    Plan,
    User,
    Route,
}

impl AuditTarget {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Plan => "plan",
            Self::User => "user",
            Self::Route => "route",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "plan" => Some(Self::Plan),
            "user" => Some(Self::User),
            "route" => Some(Self::Route),
            _ => None,
        }
    }
}

/// The changes a system admin can make.
pub mod actions {
    pub const PLAN_CREATE: &str = "plan.create";
    pub const PLAN_UPDATE: &str = "plan.update";
    pub const PLAN_DELETE: &str = "plan.delete";
    pub const USER_PLAN_SET: &str = "user.plan.set";
    pub const USER_GRANT_SET: &str = "user.grant.set";
    pub const USER_GRANT_DELETE: &str = "user.grant.delete";
    pub const USER_BLOCK: &str = "user.block";
    pub const USER_UNBLOCK: &str = "user.unblock";
    pub const ROUTE_BLOCK: &str = "route.block";
    pub const ROUTE_UNBLOCK: &str = "route.unblock";
    pub const ROUTE_KEEP_BLOCKED: &str = "route.keep_blocked";
}

/// One recorded change. Entries are never edited or deleted.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct AuditEntry {
    pub id: Uuid,
    pub at: DateTime<Utc>,
    pub actor_id: String,
    pub actor_email: Option<String>,
    pub action: String,
    pub target_type: String,
    pub target_id: String,
    /// The target's name now: a user's email, a route's short URL or a
    /// plan's name (as recorded, once deleted). Absent if it is gone. Found
    /// when reading; not stored.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_label: Option<String>,
    pub before: Option<Value>,
    pub after: Option<Value>,
    pub reason: Option<String>,
}

impl AuditEntry {
    pub fn new(
        actor: &Actor,
        action: &str,
        target: AuditTarget,
        target_id: impl Into<String>,
        before: Option<Value>,
        after: Option<Value>,
    ) -> Self {
        Self {
            id: Uuid::new_v4(),
            at: Utc::now(),
            actor_id: actor.id.clone(),
            actor_email: actor.email.clone(),
            action: action.to_string(),
            target_type: target.as_str().to_string(),
            target_id: target_id.into(),
            target_label: None,
            before,
            after,
            reason: actor.reason.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reasons_are_trimmed_and_limited() {
        let admin = Actor::new("a", None);
        assert_eq!(admin.clone().with_reason("  spam ").unwrap().reason.as_deref(), Some("spam"));
        assert!(admin.clone().with_reason("   ").is_err());
        assert!(admin.clone().with_reason(&"x".repeat(501)).is_err());
        assert!(admin.with_reason(&"x".repeat(500)).is_ok());
    }

    #[test]
    fn entries_carry_the_actor_and_reason() {
        let admin = Actor::new("a", Some("a@x.test".into())).with_reason("phishing").unwrap();
        let entry = AuditEntry::new(&admin, actions::ROUTE_BLOCK, AuditTarget::Route, "r1", None, None);
        assert_eq!((entry.actor_id.as_str(), entry.actor_email.as_deref()), ("a", Some("a@x.test")));
        assert_eq!((entry.target_type.as_str(), entry.reason.as_deref()), ("route", Some("phishing")));
    }
}
