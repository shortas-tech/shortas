//! Who may see which analytics, and the `monthly_clicks` gate on them.
//!
//! Shared by the REST controllers and the MCP tools so that neither surface
//! can skip a check the other applies.

use std::sync::Arc;

use uuid::Uuid;

use crate::application::services::EntitlementService;
use crate::domain::entities::{ApiError, Route};
use crate::domain::traits::{RouteRepository, WorkspaceRepository};

type Result<T> = std::result::Result<T, ApiError>;

/// Parses `workspace_id` and checks the caller belongs to that workspace.
///
/// An unparseable ID is a validation error; a non-member is forbidden. A
/// repository failure is also treated as forbidden, never as access.
pub async fn require_workspace_member(
    workspaces: &dyn WorkspaceRepository,
    workspace_id: &str,
    user_id: &str,
) -> Result<Uuid> {
    let uuid = Uuid::parse_str(workspace_id).map_err(|_| ApiError::validation("Invalid workspace ID"))?;
    if !workspaces.user_has_access(uuid, user_id).await.unwrap_or(false) {
        return Err(ApiError::forbidden());
    }
    Ok(uuid)
}

/// Owner filter for listing or searching routes: scoped to a workspace the
/// caller belongs to, routes of every member are included (`None`);
/// unscoped, only the caller's own routes (`Some(user_id)`).
pub async fn route_owner_filter<'a>(
    workspaces: &dyn WorkspaceRepository,
    workspace_id: Option<&str>,
    user_id: &'a str,
) -> Result<Option<&'a str>> {
    match workspace_id {
        Some(wid) => {
            require_workspace_member(workspaces, wid, user_id).await?;
            Ok(None)
        }
        None => Ok(Some(user_id)),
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

    /// Validate that the caller is a member of the given workspace before
    /// trusting it as a filter. Returns `Ok(None)` when no workspace_id was
    /// supplied, `Ok(Some(id))` when the caller is a verified member, or a
    /// validation/forbidden error otherwise — never silently drops or ignores
    /// an invalid/unauthorized workspace_id.
    pub async fn validate_workspace_id(&self, workspace_id: Option<&str>, user_id: &str) -> Result<Option<String>> {
        let Some(wid) = workspace_id else {
            return Ok(None);
        };
        require_workspace_member(self.workspaces.as_ref(), wid, user_id).await?;
        Ok(Some(wid.to_string()))
    }

    /// The owner_id filter to pass to click-aggregator. ClickHouse ANDs
    /// owner_id and workspace_id (and route_id, when given) together, so pinning
    /// owner_id to the caller is only correct when nothing more specific already
    /// scopes the query - a route created in a shared workspace by an admin (or
    /// just viewed by any member) is stored with the workspace *owner's* id as
    /// owner_id (see RouteService::resolve_route_owner), not the viewing
    /// member's, so ANDing owner_id=caller on top would silently zero out that
    /// route's stats for everyone but its owner.
    ///
    /// - `route_id` given: the caller must have read access to that specific
    ///   route (owner, or a member of its workspace - any role, matching
    ///   `RouteService::validate_read_access`); once confirmed, route_id alone
    ///   scopes the query, so no owner_id filter is added.
    /// - `workspace_id` given (already membership-validated by the caller):
    ///   no owner_id filter - show every member's routes in that workspace.
    /// - Neither given: scope to the caller's own routes, as before.
    ///
    /// Also refuses with upgrade required while the Owner whose clicks the query
    /// covers is over their `monthly_clicks` limit.
    pub async fn resolve_owner_filter<'a>(
        &self,
        user_id: &'a str,
        route_id: Option<&str>,
        workspace_id: &Option<String>,
    ) -> Result<Option<&'a str>> {
        if let Some(rid) = route_id {
            let route_uuid = Uuid::parse_str(rid).map_err(|_| ApiError::validation("Invalid route ID"))?;
            let route = self
                .routes
                .get_by_id(route_uuid)
                .await?
                .ok_or_else(|| ApiError::not_found("Route", rid))?;

            let has_access = if route.properties.owner_id.as_deref() == Some(user_id) {
                true
            } else if let Some(wid) = route.properties.workspace_id.as_deref() {
                match Uuid::parse_str(wid) {
                    Ok(workspace_uuid) => self
                        .workspaces
                        .user_has_access(workspace_uuid, user_id)
                        .await
                        .unwrap_or(false),
                    Err(_) => false,
                }
            } else {
                false
            };

            if !has_access {
                return Err(ApiError::forbidden());
            }

            self.require_analytics_for_route(&route, user_id).await?;
            return Ok(None);
        }

        if let Some(wid) = workspace_id {
            self.require_analytics_for_workspace(wid).await?;
            return Ok(None);
        }

        self.entitlements.require_analytics(user_id).await?;
        Ok(Some(user_id))
    }

    /// Analytics of a workspace follow its Owner's `monthly_clicks` limit.
    pub async fn require_analytics_for_workspace(&self, workspace_id: &str) -> Result<()> {
        let uuid = Uuid::parse_str(workspace_id).map_err(|_| ApiError::validation("Invalid workspace ID"))?;
        self.entitlements.require_workspace_analytics(uuid).await
    }

    /// A route's analytics follow the Owner of its workspace, or, for a route
    /// outside any workspace, the user who owns it.
    pub async fn require_analytics_for_route(&self, route: &Route, fallback: &str) -> Result<()> {
        if let Some(wid) = route.properties.workspace_id.as_deref() {
            if let Ok(uuid) = Uuid::parse_str(wid) {
                return self.entitlements.require_workspace_analytics(uuid).await;
            }
        }
        let owner = route.properties.owner_id.as_deref().unwrap_or(fallback);
        self.entitlements.require_analytics(owner).await
    }

    /// Access, then the click-limit gate, for one workspace's analytics: the
    /// caller must be a member of the workspace.
    pub async fn authorize_workspace(&self, user_id: &str, workspace_id: &str) -> Result<()> {
        let uuid = require_workspace_member(self.workspaces.as_ref(), workspace_id, user_id).await?;
        self.entitlements.require_workspace_analytics(uuid).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Utc;
    use crate::domain::entities::{EntitlementKey, EntitlementValue, ErrorCode, Plan, RouteProperties};
    use crate::domain::traits::{MockClickCounter, MockPlanRepository, MockRouteRepository, MockWorkspaceRepository, UserPlan};

    /// "over" owns `over_ws` and is past a limit of 10,000 clicks; "under"
    /// owns `under_ws` and is within it. The caller "viewer" is a member of
    /// both and over their own limit too; "stranger" is a member of neither.
    fn scope(over_ws: Uuid, under_ws: Uuid, route: Route) -> AnalyticsAccess {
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
        routes.expect_get_by_id().returning(move |_| Ok(Some(route.clone())));
        AnalyticsAccess::new(
            Arc::new(routes),
            workspaces.clone(),
            Arc::new(EntitlementService::new(Arc::new(plans), workspaces).with_clicks(Arc::new(clicks))),
        )
    }

    fn route_in(workspace: Uuid, owner: &str) -> Route {
        Route {
            properties: RouteProperties {
                workspace_id: Some(workspace.to_string()),
                owner_id: Some(owner.into()),
                ..Default::default()
            },
            ..Default::default()
        }
    }

    fn is_click_limit(err: ApiError) -> bool {
        err.code == ErrorCode::UpgradeRequired && err.entitlement.is_some_and(|d| d.key == "monthly_clicks")
    }

    fn members_except_stranger() -> MockWorkspaceRepository {
        let mut workspaces = MockWorkspaceRepository::new();
        workspaces.expect_user_has_access().returning(|_, user| Ok(user != "stranger"));
        workspaces
    }

    #[tokio::test]
    async fn workspace_analytics_follow_the_workspace_owner() {
        let (over, under) = (Uuid::new_v4(), Uuid::new_v4());
        let scope = scope(over, under, route_in(over, "over"));

        let err = scope.resolve_owner_filter("viewer", None, &Some(over.to_string())).await.unwrap_err();
        assert!(is_click_limit(err));

        // The viewer is over their own limit, but this Owner is not.
        let filter = scope.resolve_owner_filter("viewer", None, &Some(under.to_string())).await.unwrap();
        assert_eq!(filter, None);
    }

    #[tokio::test]
    async fn route_analytics_follow_the_route_workspace_owner() {
        let (over, under) = (Uuid::new_v4(), Uuid::new_v4());
        let route_id = Uuid::new_v4().to_string();

        let blocked = scope(over, under, route_in(over, "over"));
        assert!(is_click_limit(blocked.resolve_owner_filter("viewer", Some(&route_id), &None).await.unwrap_err()));

        let open = scope(over, under, route_in(under, "under"));
        open.resolve_owner_filter("viewer", Some(&route_id), &None).await.unwrap();
    }

    #[tokio::test]
    async fn unscoped_analytics_follow_the_caller() {
        let (over, under) = (Uuid::new_v4(), Uuid::new_v4());
        let scope = scope(over, under, route_in(over, "over"));
        assert!(is_click_limit(scope.resolve_owner_filter("viewer", None, &None).await.unwrap_err()));
        assert_eq!(scope.resolve_owner_filter("under", None, &None).await.unwrap(), Some("under"));
        assert!(is_click_limit(scope.authorize_workspace("viewer", &over.to_string()).await.unwrap_err()));
        scope.authorize_workspace("viewer", &under.to_string()).await.unwrap();
    }

    #[tokio::test]
    async fn callers_outside_the_workspace_are_refused() {
        let (over, under) = (Uuid::new_v4(), Uuid::new_v4());
        let route_id = Uuid::new_v4().to_string();
        // Within the click limit, so only access can refuse.
        let scope = scope(over, under, route_in(under, "under"));

        let err = scope.resolve_owner_filter("stranger", Some(&route_id), &None).await.unwrap_err();
        assert_eq!(err.code, ErrorCode::Forbidden);
        let err = scope.authorize_workspace("stranger", &under.to_string()).await.unwrap_err();
        assert_eq!(err.code, ErrorCode::Forbidden);

        // The route's owner keeps access without being looked up as a member.
        scope.resolve_owner_filter("under", Some(&route_id), &None).await.unwrap();
        let err = scope.authorize_workspace("viewer", "not-a-uuid").await.unwrap_err();
        assert_eq!(err.code, ErrorCode::ValidationError);
    }

    #[tokio::test]
    async fn validate_workspace_id_checks_membership() {
        let (over, under) = (Uuid::new_v4(), Uuid::new_v4());
        let scope = scope(over, under, route_in(under, "under"));

        assert_eq!(scope.validate_workspace_id(None, "stranger").await.unwrap(), None);
        let wid = under.to_string();
        assert_eq!(scope.validate_workspace_id(Some(&wid), "viewer").await.unwrap(), Some(wid.clone()));
        assert_eq!(scope.validate_workspace_id(Some(&wid), "stranger").await.unwrap_err().code, ErrorCode::Forbidden);
        assert_eq!(scope.validate_workspace_id(Some("nope"), "viewer").await.unwrap_err().code, ErrorCode::ValidationError);
    }

    #[tokio::test]
    async fn route_owner_filter_scopes_by_workspace_membership() {
        let workspaces = members_except_stranger();
        let wid = Uuid::new_v4().to_string();

        assert_eq!(route_owner_filter(&workspaces, None, "viewer").await.unwrap(), Some("viewer"));
        assert_eq!(route_owner_filter(&workspaces, Some(&wid), "viewer").await.unwrap(), None);
        assert_eq!(route_owner_filter(&workspaces, Some(&wid), "stranger").await.unwrap_err().code, ErrorCode::Forbidden);
        assert_eq!(route_owner_filter(&workspaces, Some("nope"), "viewer").await.unwrap_err().code, ErrorCode::ValidationError);
    }

    #[tokio::test]
    async fn membership_lookup_failure_is_forbidden() {
        let mut workspaces = MockWorkspaceRepository::new();
        workspaces
            .expect_user_has_access()
            .returning(|_, _| Err(ApiError::internal("db down")));
        let err = require_workspace_member(&workspaces, &Uuid::new_v4().to_string(), "viewer").await.unwrap_err();
        assert_eq!(err.code, ErrorCode::Forbidden);
    }
}
