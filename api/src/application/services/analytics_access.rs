//! Who may see which analytics, and the `monthly_clicks` gate on them.
//!
//! Shared by the REST controllers and the MCP tools so that neither surface
//! can skip a check the other applies.

use std::sync::Arc;

use uuid::Uuid;

use crate::application::services::EntitlementService;
use crate::domain::entities::ApiError;
use crate::domain::traits::{RouteFilters, RouteRepository, WorkspaceRepository};

type Result<T> = std::result::Result<T, ApiError>;

/// Checks that the caller belongs to the workspace. A repository failure is
/// treated as forbidden, never as access.
pub async fn require_workspace_member(
    workspaces: &dyn WorkspaceRepository,
    workspace: Uuid,
    user_id: &str,
) -> Result<()> {
    if workspaces.user_has_access(workspace, user_id).await.unwrap_or(false) {
        Ok(())
    } else {
        Err(ApiError::forbidden())
    }
}

/// Which clicks to count: a workspace's, or a single route's.
///
/// Clicks keep the workspace their route was in when it was clicked. A route's
/// are therefore asked for by the route alone, to include those from before it
/// was moved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClickScope {
    Workspace(String),
    Route(String),
}

impl ClickScope {
    pub fn workspace_id(&self) -> Option<&str> {
        match self {
            Self::Workspace(id) => Some(id),
            Self::Route(_) => None,
        }
    }

    pub fn route_id(&self) -> Option<&str> {
        match self {
            Self::Workspace(_) => None,
            Self::Route(id) => Some(id),
        }
    }
}

/// What scoping and gating an analytics query needs.
pub struct AnalyticsAccess {
    routes: Arc<dyn RouteRepository>,
    workspaces: Arc<dyn WorkspaceRepository>,
    entitlements: Arc<EntitlementService>,
}

impl AnalyticsAccess {
    pub fn new(
        routes: Arc<dyn RouteRepository>,
        workspaces: Arc<dyn WorkspaceRepository>,
        entitlements: Arc<EntitlementService>,
    ) -> Self {
        Self { routes, workspaces, entitlements }
    }

    /// Access, then the click-limit gate, for one workspace's analytics: the
    /// caller must be a member, and its Owner within `monthly_clicks`.
    pub async fn authorize_workspace(&self, user_id: &str, workspace: Uuid) -> Result<()> {
        require_workspace_member(self.workspaces.as_ref(), workspace, user_id).await?;
        self.entitlements.require_workspace_analytics(workspace).await
    }

    /// The clicks of `workspace`, or of its route `route_id`, for a caller who
    /// may see them.
    pub async fn scope(&self, user_id: &str, workspace: Uuid, route_id: Option<&str>) -> Result<ClickScope> {
        self.authorize_workspace(user_id, workspace).await?;
        let Some(route_id) = route_id else {
            return Ok(ClickScope::Workspace(workspace.to_string()));
        };
        let id = Uuid::parse_str(route_id).map_err(|_| ApiError::validation("Invalid route ID"))?;
        self.require_routes_in(workspace, &[id]).await?;
        Ok(ClickScope::Route(id.to_string()))
    }

    /// Not found unless every one of the routes is in `workspace`.
    pub async fn require_routes_in(&self, workspace: Uuid, ids: &[Uuid]) -> Result<()> {
        let filters = RouteFilters { workspace_id: Some(workspace), ids: Some(ids.to_vec()), ..Default::default() };
        let found = self.routes.list(1, ids.len().max(1) as i32, filters).await?.items;
        match ids.iter().find(|id| !found.iter().any(|route| route.id == **id)) {
            Some(missing) => Err(ApiError::not_found("Route", &missing.to_string())),
            None => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Utc;
    use crate::domain::entities::{EntitlementKey, EntitlementValue, ErrorCode, Plan, Route, RouteProperties};
    use crate::domain::traits::{MockClickCounter, MockPlanRepository, MockRouteRepository, MockWorkspaceRepository, PaginatedResult, UserPlan};

    /// "over" owns `over_ws` and is past a limit of 10,000 clicks; "under"
    /// owns `under_ws` and is within it. The caller "viewer" is a member of
    /// both and over their own limit too; "stranger" is a member of neither.
    fn access(over_ws: Uuid, under_ws: Uuid, route: Route) -> AnalyticsAccess {
        let mut plans = MockPlanRepository::new();
        plans.expect_user_plan().returning(|_| {
            Ok(Some(UserPlan {
                plan: Plan {
                    id: Uuid::nil(),
                    key: "free".into(),
                    name: "Free".into(),
                    price: None,
                    is_default: true,
                    entitlements: [(EntitlementKey::MonthlyClicks, EntitlementValue::Limit(Some(10_000)))].into(),
                    created_at: Utc::now(),
                    updated_at: Utc::now(),
                },
                grants: vec![],
            }))
        });
        let mut clicks = MockClickCounter::new();
        clicks
            .expect_clicks_between()
            .returning(|owner, _, _| Ok(if owner == "under" { 500 } else { 12_000 }));
        let mut workspaces = MockWorkspaceRepository::new();
        workspaces.expect_user_has_access().returning(|_, user| Ok(user != "stranger"));
        workspaces
            .expect_get_owner_user_id()
            .returning(move |ws| Ok(Some(if ws == over_ws { "over" } else if ws == under_ws { "under" } else { "?" }.into())));
        let workspaces: Arc<dyn WorkspaceRepository> = Arc::new(workspaces);
        let mut routes = MockRouteRepository::new();
        routes.expect_list().returning(move |page, size, filters| {
            let found = filters.workspace_id == Some(route.properties.workspace_id)
                && filters.ids.is_some_and(|ids| ids.contains(&route.id));
            Ok(PaginatedResult::new(if found { vec![route.clone()] } else { vec![] }, 0, page, size))
        });
        AnalyticsAccess::new(
            Arc::new(routes),
            workspaces.clone(),
            Arc::new(EntitlementService::new(Arc::new(plans), workspaces).with_clicks(Arc::new(clicks))),
        )
    }

    fn route_in(workspace: Uuid) -> Route {
        Route {
            id: Uuid::new_v4(),
            properties: RouteProperties { workspace_id: workspace, ..Default::default() },
            ..Default::default()
        }
    }

    fn is_click_limit(err: ApiError) -> bool {
        err.code == ErrorCode::UpgradeRequired && err.entitlement.is_some_and(|d| d.key == "monthly_clicks")
    }

    #[tokio::test]
    async fn analytics_follow_the_workspace_owner() {
        let (over, under) = (Uuid::new_v4(), Uuid::new_v4());
        let route = route_in(over);
        let id = route.id.to_string();
        let blocked = access(over, under, route);
        assert!(is_click_limit(blocked.scope("viewer", over, None).await.unwrap_err()));
        assert!(is_click_limit(blocked.scope("viewer", over, Some(&id)).await.unwrap_err()));

        // The viewer is over their own limit, but this Owner is not.
        assert_eq!(blocked.scope("viewer", under, None).await.unwrap(), ClickScope::Workspace(under.to_string()));
    }

    #[tokio::test]
    async fn a_routes_clicks_are_asked_for_by_the_route_alone() {
        let (over, under) = (Uuid::new_v4(), Uuid::new_v4());
        let route = route_in(under);
        let id = route.id.to_string();
        let scope = access(over, under, route).scope("viewer", under, Some(&id)).await.unwrap();
        assert_eq!((scope.workspace_id(), scope.route_id()), (None, Some(id.as_str())));
    }

    #[tokio::test]
    async fn a_route_of_another_workspace_is_not_found() {
        let (over, under) = (Uuid::new_v4(), Uuid::new_v4());
        let route = route_in(over);
        let id = route.id;
        let access = access(over, under, route);
        let err = access.scope("viewer", under, Some(&id.to_string())).await.unwrap_err();
        assert_eq!(err.code, ErrorCode::NotFound);
        access.require_routes_in(over, &[id]).await.unwrap();
        let err = access.require_routes_in(over, &[id, Uuid::new_v4()]).await.unwrap_err();
        assert_eq!(err.code, ErrorCode::NotFound);
        let err = access.scope("viewer", under, Some("nope")).await.unwrap_err();
        assert_eq!(err.code, ErrorCode::ValidationError);
    }

    #[tokio::test]
    async fn callers_outside_the_workspace_are_refused() {
        let (over, under) = (Uuid::new_v4(), Uuid::new_v4());
        let route = route_in(under);
        let id = route.id.to_string();
        // Within the click limit, so only access can refuse.
        let access = access(over, under, route);
        for route_id in [None, Some(id.as_str())] {
            let err = access.scope("stranger", under, route_id).await.unwrap_err();
            assert_eq!(err.code, ErrorCode::Forbidden);
        }
        let err = access.authorize_workspace("stranger", under).await.unwrap_err();
        assert_eq!(err.code, ErrorCode::Forbidden);
    }

    #[tokio::test]
    async fn membership_lookup_failure_is_forbidden() {
        let mut workspaces = MockWorkspaceRepository::new();
        workspaces
            .expect_user_has_access()
            .returning(|_, _| Err(ApiError::internal("db down")));
        let err = require_workspace_member(&workspaces, Uuid::new_v4(), "viewer").await.unwrap_err();
        assert_eq!(err.code, ErrorCode::Forbidden);
    }
}
