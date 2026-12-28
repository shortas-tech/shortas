//! Requests inside a workspace: which one, and whether the caller belongs to it.

use salvo::http::Method;
use salvo::prelude::*;
use uuid::Uuid;

use super::{render_error, AppState, DepotExt, UserExt};
use crate::application::services::require_workspace_member;
use crate::domain::entities::{ApiError, Result};

/// The workspace in a request's path, and the caller, who belongs to it. What
/// they may do there depends on their role, which the services check.
#[derive(Debug, Clone)]
pub struct WorkspaceScope {
    pub workspace_id: Uuid,
    pub user_id: String,
}

/// Lets only members of the workspace `{workspace_id}` through, and leaves a
/// [`WorkspaceScope`] for the handler.
#[handler]
pub async fn members_only(req: &mut Request, depot: &mut Depot, res: &mut Response, ctrl: &mut FlowCtrl) {
    // Browsers send preflight requests without signing in.
    if req.method() != Method::OPTIONS {
        match scope_of(req, depot).await {
            Ok(scope) => {
                depot.insert_typed(scope);
            }
            Err(e) => {
                render_error(res, e);
                ctrl.skip_rest();
                return;
            }
        }
    }
    ctrl.call_next(req, depot, res).await;
}

async fn scope_of(req: &Request, depot: &Depot) -> Result<WorkspaceScope> {
    let app_state = depot.app_state().map_err(|e| ApiError::internal(e.to_string()))?;
    let user_id = depot.user_id().map_err(|e| ApiError::unauthorized(e.to_string()))?;
    let workspace_id =
        req.param::<Uuid>("workspace_id").ok_or_else(|| ApiError::validation("Invalid workspace ID"))?;
    require_workspace_member(app_state.workspace_repo.as_ref(), workspace_id, &user_id).await?;
    Ok(WorkspaceScope { workspace_id, user_id })
}

/// The app state and the scope left by [`members_only`], or `None` after
/// rendering the error.
pub fn state_and_scope<'a>(depot: &'a Depot, res: &mut Response) -> Option<(&'a AppState, &'a WorkspaceScope)> {
    match (depot.app_state(), depot.get_typed::<WorkspaceScope>()) {
        (Ok(state), Ok(scope)) => Some((state, scope)),
        _ => {
            render_error(res, ApiError::internal("No workspace in the request context"));
            None
        }
    }
}

/// A route ID in the path, or `None` after rendering the error.
pub fn route_id_param(req: &Request, res: &mut Response) -> Option<Uuid> {
    let id = req.param::<Uuid>("route_id");
    if id.is_none() {
        render_error(res, ApiError::validation("Invalid route ID"));
    }
    id
}
