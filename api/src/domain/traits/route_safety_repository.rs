//! Applies the results of safety checks.

use async_trait::async_trait;
use uuid::Uuid;

use crate::domain::entities::{Result, SafetyCheck};

#[cfg_attr(any(test, feature = "mocks"), mockall::automock)]
#[async_trait]
pub trait RouteSafetyRepository: Send + Sync {
    /// Record what a check found, and block the route unless an administrator
    /// allowed exactly these threats. A pass never unblocks. The route is
    /// queued for the router in the same transaction when its block changes.
    /// Findings at addresses the route no longer has are ignored, and so is a
    /// route that no longer exists. Safe to repeat.
    async fn apply(&self, route_id: Uuid, check: &SafetyCheck) -> Result<()>;
}
