//! Admin panel endpoints: overview, users, routes, blocks and the audit log.
//! System admins only (realm role `admin`); plans and grants live in
//! `plan_admin`.

use std::sync::Arc;

use chrono::{DateTime, Utc};
use salvo::prelude::*;

use super::{admin_tenants, cors_preflight};
use super::plan_admin::{body, require_admin, user_param};
use super::plans::uuid_param;
use super::plans::respond;
use crate::application::services::BlockedUsers;
use crate::domain::entities::{Actor, ApiError, AuditTarget, Finding, Findings, Result};
use crate::domain::traits::{
    AdminRepository, AuditFilters, Cursor, DomainFilter, EffectiveStatus, Overview, RouteFiltersAdmin, UserFilters,
};
use crate::infrastructure::http_clients::{ClickRouterClient, DomainVerifierClient};
use crate::presentation::middleware::{render_error, render_no_content, time_param};

/// How long the overview is served from memory: figures are current to
/// within a minute without counting every route on every request.
pub const OVERVIEW_TTL: std::time::Duration = std::time::Duration::from_secs(30);

/// The last overview, shared by every request on this instance.
#[derive(Default)]
pub struct OverviewCache {
    last: tokio::sync::Mutex<Option<(Overview, std::time::Instant)>>,
}

impl OverviewCache {
    async fn get(&self, repo: &dyn AdminRepository) -> Result<Overview> {
        // Held while counting, so concurrent requests count once.
        let mut last = self.last.lock().await;
        if let Some((overview, at)) = last.as_ref() {
            if at.elapsed() < OVERVIEW_TTL {
                return Ok(overview.clone());
            }
        }
        let overview = repo.overview().await?;
        *last = Some((overview.clone(), std::time::Instant::now()));
        Ok(overview)
    }
}

/// What the admin endpoints need, injected into the depot beside `AppState`
/// so tests can supply their own.
#[derive(Clone)]
pub struct AdminServices {
    pub repo: Arc<dyn AdminRepository>,
    /// Forgotten on a user block or unblock, so it applies at once here.
    pub blocked_users: Arc<BlockedUsers>,
    pub overview: Arc<OverviewCache>,
    /// Reads a domain's certificate.
    pub router: Arc<ClickRouterClient>,
    /// Reads the DNS records custom domains need.
    pub verifier: Arc<DomainVerifierClient>,
}

pub(super) fn services(depot: &Depot) -> Result<&AdminServices> {
    depot.get_typed::<AdminServices>().map_err(|_| ApiError::internal("Admin services not found in depot"))
}

/// `admin/audit`, `admin/overview`, `admin/users...`, `admin/routes...`,
/// `admin/domains...` and `admin/workspaces...`.
pub fn admin_controller() -> Router {
    Router::with_path("admin")
        .push(Router::with_path("audit").get(list_audit).options(cors_preflight))
        .push(Router::with_path("overview").get(get_overview).options(cors_preflight))
        .push(Router::with_path("routes").get(list_routes).options(cors_preflight))
        .push(
            Router::with_path("routes/{route_id}")
                .get(get_route)
                .options(cors_preflight)
                .push(Router::with_path("block").post(block_route).options(cors_preflight))
                .push(Router::with_path("unblock").post(unblock_route).options(cors_preflight))
                .push(Router::with_path("keep-blocked").post(keep_route_blocked).options(cors_preflight)),
        )
        .push(Router::with_path("reviews").get(list_reviews).options(cors_preflight))
        .push(Router::with_path("users").get(list_users).options(cors_preflight))
        .push(
            Router::with_path("users/{user_id}")
                .get(get_user)
                .options(cors_preflight)
                .push(Router::with_path("block").post(block_user).options(cors_preflight))
                .push(Router::with_path("unblock").post(unblock_user).options(cors_preflight)),
        )
        .push(admin_tenants::domains_router())
        .push(admin_tenants::workspaces_router())
}

/// Users in total, per plan and blocked; workspaces; domains; and main routes
/// by the status the router serves. Up to 30 seconds old.
#[endpoint(operation_id = "admin_get_overview", summary = "Service overview", tags("Admin"))]
pub async fn get_overview(depot: &mut Depot, res: &mut Response) {
    let result = async {
        require_admin(depot)?;
        let s = services(depot)?;
        s.overview.get(s.repo.as_ref()).await
    }
    .await;
    respond(res, result);
}

pub(super) fn flag(req: &Request, name: &str) -> Result<Option<bool>> {
    match text(req, name).as_deref() {
        None => Ok(None),
        Some("true") => Ok(Some(true)),
        Some("false") => Ok(Some(false)),
        Some(_) => Err(ApiError::validation(format!("{name} must be true or false"))),
    }
}

fn uuid_query(req: &Request, name: &str) -> Result<Option<uuid::Uuid>> {
    text(req, name)
        .map(|v| v.parse().map_err(|_| ApiError::validation(format!("{name} must be a UUID"))))
        .transpose()
}

/// Users, newest first, with their plan, block and what they own. Filters:
/// `q` (part of the email or name), `plan_id`, `blocked` (true or
/// false), and `cursor` from the previous page.
#[endpoint(
    operation_id = "admin_list_users",
    summary = "List users",
    tags("Admin"),
    parameters(
        ("q" = Option<String>, Query, description = "Part of the email or name"),
        ("plan_id" = Option<String>, Query, description = "Only users on this plan"),
        ("blocked" = Option<bool>, Query, description = "Only blocked users, or only others"),
        ("cursor" = Option<String>, Query, description = "`next_cursor` of the previous page"),
        ("limit" = Option<i64>, Query, description = "Entries on a page: 50, at most 200")
    )
)]
pub async fn list_users(req: &mut Request, depot: &mut Depot, res: &mut Response) {
    let result = async {
        require_admin(depot)?;
        let filters = UserFilters {
            q: text(req, "q"),
            plan_id: uuid_query(req, "plan_id")?,
            blocked: flag(req, "blocked")?,
            cursor: text(req, "cursor").map(|c| Cursor::<String>::parse(&c)).transpose()?,
            limit: limit(req),
        };
        services(depot)?.repo.users(filters).await
    }
    .await;
    respond(res, result);
}

/// A user with the workspaces they own. Their plan, grants and effective
/// entitlements are at `admin/users/{user_id}/plan`.
#[endpoint(operation_id = "admin_get_user", summary = "Get a user", tags("Admin"))]
pub async fn get_user(req: &mut Request, depot: &mut Depot, res: &mut Response) {
    let result = async {
        require_admin(depot)?;
        let id = user_param(req)?;
        services(depot)?.repo.user(&id).await?.ok_or_else(|| ApiError::not_found("User", &id))
    }
    .await;
    respond(res, result);
}

/// Main routes of every workspace, newest first. Filters: `status` (active,
/// safety, admin or plan), `threat` (such as MALWARE), `owner_id`,
/// `domain` (domain name or id), `workspace_id`, `allowed` (true for routes an administrator
/// allowed although they are flagged), `q` (part of the short URL or
/// destination), and `cursor` from the previous page.
#[endpoint(
    operation_id = "admin_list_routes",
    summary = "List routes",
    tags("Admin"),
    parameters(
        ("status" = Option<String>, Query, description = "active, safety, admin or plan"),
        ("threat" = Option<String>, Query, description = "Threat type, such as MALWARE"),
        ("owner_id" = Option<String>, Query, description = "Only routes of this user"),
        ("domain" = Option<String>, Query, description = "Domain name or ID"),
        ("workspace_id" = Option<String>, Query, description = "Only routes in this workspace"),
        ("allowed" = Option<bool>, Query, description = "Only flagged routes an administrator allowed, or only others"),
        ("q" = Option<String>, Query, description = "Part of the short URL or destination"),
        ("cursor" = Option<String>, Query, description = "`next_cursor` of the previous page"),
        ("limit" = Option<i64>, Query, description = "Entries on a page: 50, at most 200")
    )
)]
pub async fn list_routes(req: &mut Request, depot: &mut Depot, res: &mut Response) {
    let result = async {
        require_admin(depot)?;
        let status = text(req, "status")
            .map(|s| {
                EffectiveStatus::parse(&s)
                    .ok_or_else(|| ApiError::validation("status must be active, safety, admin or plan"))
            })
            .transpose()?;
        let filters = RouteFiltersAdmin {
            status,
            threat: text(req, "threat"),
            owner_id: text(req, "owner_id"),
            domain: text(req, "domain").map(|d| DomainFilter::parse(&d)),
            workspace_id: uuid_query(req, "workspace_id")?,
            allowed: flag(req, "allowed")?,
            q: text(req, "q"),
            cursor: cursor(req)?,
            limit: limit(req),
        };
        services(depot)?.repo.routes(filters).await
    }
    .await;
    respond(res, result);
}

/// Main routes whose safety block waits for an administrator's decision,
/// longest first, with what was flagged. Routes an administrator stopped,
/// themselves or through their Owner, are left out. `cursor` from the
/// previous page.
#[endpoint(
    operation_id = "admin_list_reviews",
    summary = "List safety blocks to review",
    tags("Admin"),
    parameters(
        ("cursor" = Option<String>, Query, description = "`next_cursor` of the previous page"),
        ("limit" = Option<i64>, Query, description = "Entries on a page: 50, at most 200")
    )
)]
pub async fn list_reviews(req: &mut Request, depot: &mut Depot, res: &mut Response) {
    let result = async {
        require_admin(depot)?;
        services(depot)?.repo.reviews(cursor(req)?, limit(req)).await
    }
    .await;
    respond(res, result);
}

/// One main route, with why it is blocked, its workspace and its Owner.
#[endpoint(operation_id = "admin_get_route", summary = "Get a route", tags("Admin"))]
pub async fn get_route(req: &mut Request, depot: &mut Depot, res: &mut Response) {
    let result = async {
        require_admin(depot)?;
        let id = uuid_param(req, "route_id", "route")?;
        services(depot)?.repo.route(id).await?.ok_or_else(|| ApiError::not_found("Route", &id.to_string()))
    }
    .await;
    respond(res, result);
}

/// Block a user: the API refuses their requests within a minute (at once on
/// this instance), and the routes of every workspace they own are served
/// blocked. System admins and the caller cannot be blocked.
#[endpoint(operation_id = "admin_block_user", summary = "Block a user", tags("Admin"))]
pub async fn block_user(req: &mut Request, depot: &mut Depot, res: &mut Response) {
    let result = async {
        let admin = admin_with_reason(req, depot).await?;
        let id = user_param(req)?;
        let services = services(depot)?;
        services.repo.block_user(&id, &admin).await?;
        services.blocked_users.forget(&id).await;
        Ok(())
    }
    .await;
    no_content(res, result);
}

/// Lift a user's block: their API access returns and their routes are served
/// by their own status again.
#[endpoint(operation_id = "admin_unblock_user", summary = "Unblock a user", tags("Admin"))]
pub async fn unblock_user(req: &mut Request, depot: &mut Depot, res: &mut Response) {
    let result = async {
        let admin = admin_with_reason(req, depot).await?;
        let id = user_param(req)?;
        let services = services(depot)?;
        services.repo.unblock_user(&id, &admin).await?;
        services.blocked_users.forget(&id).await;
        Ok(())
    }
    .await;
    no_content(res, result);
}

/// Body of a block or unblock: why, 1 to 500 characters. Shown to admins
/// only; the route's owner and its visitors never see it.
#[derive(Debug, serde::Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct ReasonBody {
    pub reason: String,
}

/// The calling admin with the body's reason.
async fn admin_with_reason(req: &mut Request, depot: &Depot) -> Result<Actor> {
    let admin = require_admin(depot)?;
    let ReasonBody { reason } = body(req).await?;
    admin.with_reason(&reason)
}

fn no_content(res: &mut Response, result: Result<()>) {
    match result {
        Ok(()) => render_no_content(res),
        Err(e) => render_error(res, e),
    }
}

/// Block a route and its variants for every visitor, whatever its own status.
/// A safety check passing or the owner's plan restoring it does not lift it.
#[endpoint(operation_id = "admin_block_route", summary = "Block a route", tags("Admin"))]
pub async fn block_route(req: &mut Request, depot: &mut Depot, res: &mut Response) {
    let result = async {
        let admin = admin_with_reason(req, depot).await?;
        let id = uuid_param(req, "route_id", "route")?;
        services(depot)?.repo.block_route(id, &admin).await
    }
    .await;
    no_content(res, result);
}

/// Body of a decision on a safety block: why, and the findings it was made on,
/// as in the route's `safety.findings`; empty if nothing is flagged any more.
#[derive(Debug, serde::Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct ReviewBody {
    pub reason: String,
    #[salvo(schema(value_type = Option<Vec<Finding>>))]
    pub findings: Option<Findings>,
}

async fn admin_with_review(req: &mut Request, depot: &Depot) -> Result<(Actor, Option<Findings>)> {
    let admin = require_admin(depot)?;
    let ReviewBody { reason, findings } = body(req).await?;
    Ok((admin.with_reason(&reason)?, findings))
}

/// Decide that a safety block stays: the route leaves the review queue until a
/// check finds another threat, or none any more. 409 if `findings` are not
/// the current ones.
#[endpoint(operation_id = "admin_keep_route_blocked", summary = "Keep a safety block", tags("Admin"))]
pub async fn keep_route_blocked(req: &mut Request, depot: &mut Depot, res: &mut Response) {
    let result = async {
        let (admin, findings) = admin_with_review(req, depot).await?;
        let id = uuid_param(req, "route_id", "route")?;
        let findings = findings.ok_or_else(|| ApiError::validation("findings are required"))?;
        services(depot)?.repo.keep_blocked(id, findings, &admin).await
    }
    .await;
    no_content(res, result);
}

/// Lift an administrator's block and any safety block. A plan suspension
/// stays. With a safety block, `findings` is required: later checks that find
/// only those threats don't block the route again. 409 if they are not the
/// current ones.
#[endpoint(operation_id = "admin_unblock_route", summary = "Unblock a route", tags("Admin"))]
pub async fn unblock_route(req: &mut Request, depot: &mut Depot, res: &mut Response) {
    let result = async {
        let (admin, findings) = admin_with_review(req, depot).await?;
        let id = uuid_param(req, "route_id", "route")?;
        services(depot)?.repo.unblock_route(id, findings, &admin).await
    }
    .await;
    no_content(res, result);
}

/// An optional text query parameter, trimmed; empty counts as absent.
pub(super) fn text(req: &Request, name: &str) -> Option<String> {
    req.query::<String>(name).map(|v| v.trim().to_string()).filter(|v| !v.is_empty())
}

pub(super) fn cursor(req: &Request) -> Result<Option<Cursor>> {
    text(req, "cursor").map(|c| Cursor::parse(&c)).transpose()
}

pub(super) fn limit(req: &Request) -> i64 {
    req.query::<i64>("limit").unwrap_or(50).clamp(1, 200)
}

/// Admin changes, newest first. Filters: `actor_id`, `action`, `target_type`,
/// `target_id`, `from` and `to` (RFC 3339), and `cursor` from the previous page.
#[endpoint(
    operation_id = "admin_list_audit",
    summary = "List admin changes",
    tags("Admin"),
    parameters(
        ("actor_id" = Option<String>, Query, description = "Only changes by this administrator"),
        ("action" = Option<String>, Query, description = "Only this kind of change"),
        ("target_type" = Option<String>, Query, description = "plan, user or route"),
        ("target_id" = Option<String>, Query, description = "Only changes of this plan, user or route"),
        ("from" = Option<String>, Query, description = "Start (RFC 3339 time)"),
        ("to" = Option<String>, Query, description = "End, not included (RFC 3339 time)"),
        ("cursor" = Option<String>, Query, description = "`next_cursor` of the previous page"),
        ("limit" = Option<i64>, Query, description = "Entries on a page: 50, at most 200")
    )
)]
pub async fn list_audit(req: &mut Request, depot: &mut Depot, res: &mut Response) {
    let result = async {
        require_admin(depot)?;
        let target_type = text(req, "target_type");
        if target_type.as_deref().is_some_and(|t| AuditTarget::parse(t).is_none()) {
            return Err(ApiError::validation("target_type must be plan, user or route"));
        }
        let filters = AuditFilters {
            actor_id: text(req, "actor_id"),
            action: text(req, "action"),
            target_type,
            target_id: text(req, "target_id"),
            from: time_param(req, "from")?,
            to: time_param(req, "to")?,
            cursor: cursor(req)?,
            limit: limit(req),
        };
        services(depot)?.repo.audit(filters).await
    }
    .await;
    respond(res, result);
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::domain::entities::{actions, AuditEntry, UserProfile};
    use crate::domain::traits::{MockAdminRepository, Page};
    use crate::presentation::controllers::plans::tests::profile;
    use crate::settings::{ClickRouterSettings, DomainVerifierSettings};
    use salvo::test::{ResponseExt, TestClient};
    use serde_json::Value;

    pub(crate) const BASE: &str = "http://localhost/api/v1/admin";

    struct Inject {
        user: UserProfile,
        services: AdminServices,
    }

    #[async_trait::async_trait]
    impl Handler for Inject {
        async fn handle(&self, req: &mut Request, depot: &mut Depot, res: &mut Response, ctrl: &mut FlowCtrl) {
            depot.insert_typed(self.user.clone());
            depot.insert_typed(self.services.clone());
            ctrl.call_next(req, depot, res).await;
        }
    }

    fn admin_services(repo: MockAdminRepository, blocked_users: Arc<BlockedUsers>, upstream: &str) -> AdminServices {
        let (base_url, timeout_ms) = (upstream.to_string(), 5000);
        let verifier = DomainVerifierSettings { base_url: base_url.clone(), timeout_ms, txt_secret: String::new() };
        AdminServices {
            repo: Arc::new(repo),
            blocked_users,
            overview: Arc::default(),
            router: Arc::new(ClickRouterClient::new(&ClickRouterSettings { base_url, timeout_ms }).unwrap()),
            verifier: Arc::new(DomainVerifierClient::new(&verifier).unwrap()),
        }
    }

    /// A blocked-users cache in which nobody is blocked.
    pub(crate) fn unblocked_users() -> Arc<BlockedUsers> {
        let mut users = crate::domain::traits::MockUserRepository::new();
        users.expect_is_blocked().returning(|_| Ok(false));
        Arc::new(BlockedUsers::new(Arc::new(users)))
    }

    pub(crate) fn admin_router(user: UserProfile, repo: MockAdminRepository) -> Service {
        admin_router_with(user, repo, unblocked_users())
    }

    fn admin_router_with(user: UserProfile, repo: MockAdminRepository, blocked_users: Arc<BlockedUsers>) -> Service {
        admin_router_reading(user, repo, blocked_users, "http://127.0.0.1:1")
    }

    /// With the router's API and domain-verifier both at `upstream`.
    pub(crate) fn admin_router_reading(
        user: UserProfile,
        repo: MockAdminRepository,
        blocked_users: Arc<BlockedUsers>,
        upstream: &str,
    ) -> Service {
        let services = admin_services(repo, blocked_users, upstream);
        Service::new(Router::with_path("api/v1").hoop(Inject { user, services }).push(admin_controller()))
    }

    /// Blocking and unblocking pass the reason and apply at once here: the
    /// cached state is forgotten.
    #[tokio::test]
    async fn user_blocks_pass_the_reason_and_apply_at_once() {
        use std::sync::atomic::{AtomicBool, Ordering};
        let stored = Arc::new(AtomicBool::new(false));
        let mut users = crate::domain::traits::MockUserRepository::new();
        let read = stored.clone();
        users.expect_is_blocked().returning(move |_| Ok(read.load(Ordering::SeqCst)));
        let cache = Arc::new(BlockedUsers::new(Arc::new(users)));
        assert!(!cache.is_blocked("spammer").await, "cached as not blocked");

        let mut repo = MockAdminRepository::new();
        let (on_block, on_unblock) = (stored.clone(), stored.clone());
        repo.expect_block_user()
            .withf(|id, by| id == "spammer" && by.id == "admin" && by.reason.as_deref() == Some("spam campaign"))
            .times(1)
            .returning(move |_, _| {
                on_block.store(true, Ordering::SeqCst);
                Ok(())
            });
        repo.expect_unblock_user()
            .withf(|id, by| id == "spammer" && by.reason.as_deref() == Some("appeal accepted"))
            .times(1)
            .returning(move |_, _| {
                on_unblock.store(false, Ordering::SeqCst);
                Ok(())
            });
        let service = admin_router_with(profile("admin", true), repo, cache.clone());

        let res = post(format!("{BASE}/users/spammer/block"), serde_json::json!({ "reason": "spam campaign" }))
            .send(&service)
            .await;
        assert_eq!(res.status_code, Some(StatusCode::NO_CONTENT));
        assert!(cache.is_blocked("spammer").await, "applies at once");

        let res = post(format!("{BASE}/users/spammer/unblock"), serde_json::json!({ "reason": "appeal accepted" }))
            .send(&service)
            .await;
        assert_eq!(res.status_code, Some(StatusCode::NO_CONTENT));
        assert!(!cache.is_blocked("spammer").await);
    }

    #[tokio::test]
    async fn a_refused_user_block_is_reported_and_needs_a_reason() {
        let mut repo = MockAdminRepository::new();
        repo.expect_block_user()
            .returning(|_, _| Err(ApiError::new(crate::domain::entities::ErrorCode::Forbidden, "System administrators cannot be blocked")));
        let service = admin_router(profile("admin", true), repo);
        let mut res = post(format!("{BASE}/users/other-admin/block"), serde_json::json!({ "reason": "test" }))
            .send(&service)
            .await;
        assert_eq!(res.status_code, Some(StatusCode::FORBIDDEN));
        let body: Value = res.take_json().await.unwrap();
        assert!(body["message"].as_str().unwrap().contains("cannot be blocked"));

        let res = post(format!("{BASE}/users/someone/block"), serde_json::json!({ "reason": "" })).send(&service).await;
        assert_eq!(res.status_code, Some(StatusCode::BAD_REQUEST));
    }

    #[tokio::test]
    async fn user_blocks_are_for_admins_only() {
        let service = admin_router(profile("owner", false), MockAdminRepository::new());
        for action in ["block", "unblock"] {
            let res = post(format!("{BASE}/users/someone/{action}"), serde_json::json!({ "reason": "x" }))
                .send(&service)
                .await;
            assert_eq!(res.status_code, Some(StatusCode::FORBIDDEN), "{action}");
        }
    }

    #[tokio::test]
    async fn audit_passes_its_filters_and_pages() {
        let mut repo = MockAdminRepository::new();
        repo.expect_audit()
            .withf(|f| {
                f.actor_id.as_deref() == Some("a2")
                    && f.target_type.as_deref() == Some("route")
                    && f.from.is_some()
                    && f.limit == 20
                    && f.cursor.is_none()
            })
            .returning(|_| {
                let entry = AuditEntry::new(&Actor::new("a2", None), actions::ROUTE_BLOCK, AuditTarget::Route, "r1", None, None);
                Ok(Page { items: vec![entry], next_cursor: Some("next".into()) })
            });
        let service = admin_router(profile("admin", true), repo);
        let mut res = TestClient::get(format!("{BASE}/audit?actor_id=a2&target_type=route&from=2026-01-01T00:00:00Z&limit=20"))
            .send(&service)
            .await;
        assert_eq!(res.status_code, Some(StatusCode::OK));
        let body: Value = res.take_json().await.unwrap();
        assert_eq!(body["items"][0]["actor_id"], "a2");
        assert_eq!(body["items"][0]["action"], "route.block");
        assert_eq!(body["next_cursor"], "next");
    }

    #[tokio::test]
    async fn audit_rejects_bad_filters() {
        let service = admin_router(profile("admin", true), MockAdminRepository::new());
        for query in ["target_type=workspace", "from=yesterday", "cursor=nope"] {
            let res = TestClient::get(format!("{BASE}/audit?{query}")).send(&service).await;
            assert_eq!(res.status_code, Some(StatusCode::BAD_REQUEST), "{query}");
        }
    }

    fn post(path: String, body: Value) -> salvo::test::RequestBuilder {
        TestClient::post(path).json(&body)
    }

    #[tokio::test]
    async fn block_and_unblock_pass_the_admin_and_the_trimmed_reason() {
        let route = uuid::Uuid::new_v4();
        let mut repo = MockAdminRepository::new();
        repo.expect_block_route()
            .withf(move |id, by| *id == route && by.id == "admin" && by.reason.as_deref() == Some("phishing report"))
            .times(1)
            .returning(|_, _| Ok(()));
        repo.expect_unblock_route()
            .withf(move |id, findings, by| {
                *id == route && findings.is_none() && by.reason.as_deref() == Some("false positive")
            })
            .times(1)
            .returning(|_, _, _| Ok(()));
        let service = admin_router(profile("admin", true), repo);
        let res = post(format!("{BASE}/routes/{route}/block"), serde_json::json!({ "reason": "  phishing report " }))
            .send(&service)
            .await;
        assert_eq!(res.status_code, Some(StatusCode::NO_CONTENT));
        let res = post(format!("{BASE}/routes/{route}/unblock"), serde_json::json!({ "reason": "false positive" }))
            .send(&service)
            .await;
        assert_eq!(res.status_code, Some(StatusCode::NO_CONTENT));
    }

    #[tokio::test]
    async fn decisions_pass_what_was_reviewed_and_report_conflicts() {
        let route = uuid::Uuid::new_v4();
        let reviewed = serde_json::json!([{ "url": "https://a", "threat": "MALWARE" }]);
        let expected: Findings = serde_json::from_value(reviewed.clone()).unwrap();
        let mut repo = MockAdminRepository::new();
        let on = expected.clone();
        repo.expect_keep_blocked()
            .withf(move |id, findings, by| *id == route && *findings == on && by.reason.as_deref() == Some("phishing kit"))
            .times(1)
            .returning(|_, _, _| Ok(()));
        repo.expect_unblock_route()
            .withf(move |id, findings, _| *id == route && findings.as_ref() == Some(&expected))
            .times(1)
            .returning(|_, _, _| Err(ApiError::conflict("The flagged addresses have changed")));
        let service = admin_router(profile("admin", true), repo);
        let body = serde_json::json!({ "reason": "phishing kit", "findings": reviewed });
        let res = post(format!("{BASE}/routes/{route}/keep-blocked"), body.clone()).send(&service).await;
        assert_eq!(res.status_code, Some(StatusCode::NO_CONTENT));
        let res = post(format!("{BASE}/routes/{route}/unblock"), body).send(&service).await;
        assert_eq!(res.status_code, Some(StatusCode::CONFLICT));

        for bad in [
            serde_json::json!({ "reason": "x" }),
            serde_json::json!({ "reason": " ", "findings": [] }),
            serde_json::json!({ "reason": "x", "findings": [{ "url": "https://a" }] }),
        ] {
            let res = post(format!("{BASE}/routes/{route}/keep-blocked"), bad.clone()).send(&service).await;
            assert_eq!(res.status_code, Some(StatusCode::BAD_REQUEST), "{bad}");
        }
    }

    #[tokio::test]
    async fn reviews_are_paged() {
        let at = Cursor { at: DateTime::from_timestamp_micros(1_700_000_000_123_456).unwrap(), id: uuid::Uuid::new_v4() };
        let mut repo = MockAdminRepository::new();
        repo.expect_reviews()
            .withf(move |cursor, limit| *cursor == Some(at) && *limit == 20)
            .returning(|_, _| Ok(Page { items: vec![], next_cursor: Some("next".into()) }));
        let service = admin_router(profile("admin", true), repo);
        let mut res = TestClient::get(format!("{BASE}/reviews?limit=20&cursor={}", at.encode())).send(&service).await;
        assert_eq!(res.status_code, Some(StatusCode::OK));
        assert_eq!(res.take_json::<Value>().await.unwrap()["next_cursor"], "next");
        let res = TestClient::get(format!("{BASE}/reviews?cursor=nope")).send(&service).await;
        assert_eq!(res.status_code, Some(StatusCode::BAD_REQUEST));
    }

    #[tokio::test]
    async fn blocks_need_a_reason_of_1_to_500_characters() {
        let route = uuid::Uuid::new_v4();
        let service = admin_router(profile("admin", true), MockAdminRepository::new());
        for (action, body) in [
            ("block", serde_json::json!({})),
            ("block", serde_json::json!({ "reason": "   " })),
            ("unblock", serde_json::json!({ "reason": "x".repeat(501) })),
        ] {
            let res = post(format!("{BASE}/routes/{route}/{action}"), body.clone()).send(&service).await;
            assert_eq!(res.status_code, Some(StatusCode::BAD_REQUEST), "{action} {body}");
        }
        let res = post(format!("{BASE}/routes/not-a-uuid/block"), serde_json::json!({ "reason": "spam" }))
            .send(&service)
            .await;
        assert_eq!(res.status_code, Some(StatusCode::BAD_REQUEST));
    }

    /// Workspace Owners included: only a system admin can block or unblock.
    #[tokio::test]
    async fn route_blocks_are_for_admins_only() {
        let route = uuid::Uuid::new_v4();
        let service = admin_router(profile("owner", false), MockAdminRepository::new());
        for action in ["block", "unblock", "keep-blocked"] {
            let res = post(format!("{BASE}/routes/{route}/{action}"), serde_json::json!({ "reason": "mine" }))
                .send(&service)
                .await;
            assert_eq!(res.status_code, Some(StatusCode::FORBIDDEN), "{action}");
        }
    }

    #[tokio::test]
    async fn blocking_an_unknown_route_is_not_found() {
        let mut repo = MockAdminRepository::new();
        repo.expect_block_route().returning(|id, _| Err(ApiError::not_found("Route", &id.to_string())));
        let service = admin_router(profile("admin", true), repo);
        let res = post(format!("{BASE}/routes/{}/block", uuid::Uuid::new_v4()), serde_json::json!({ "reason": "spam" }))
            .send(&service)
            .await;
        assert_eq!(res.status_code, Some(StatusCode::NOT_FOUND));
    }

    #[tokio::test]
    async fn audit_is_for_admins_only() {
        let service = admin_router(profile("u", false), MockAdminRepository::new());
        let res = TestClient::get(format!("{BASE}/audit")).send(&service).await;
        assert_eq!(res.status_code, Some(StatusCode::FORBIDDEN));
    }

    fn overview() -> Overview {
        Overview {
            users: 135,
            blocked_users: 2,
            users_by_plan: vec![
                crate::domain::traits::PlanUsers { plan_id: uuid::Uuid::nil(), key: "free".into(), name: "Free".into(), users: 120 },
                crate::domain::traits::PlanUsers { plan_id: uuid::Uuid::nil(), key: "pro".into(), name: "Pro".into(), users: 15 },
            ],
            workspaces: 150,
            domains: 40,
            routes: crate::domain::traits::RouteCounts { total: 1000, active: 964, safety: 4, admin: 2, plan: 30 },
            waiting_for_review: 3,
            generated_at: Utc::now(),
        }
    }

    #[tokio::test]
    async fn the_overview_is_counted_once_per_30_seconds() {
        let mut repo = MockAdminRepository::new();
        repo.expect_overview().times(1).returning(|| Ok(overview()));
        let service = admin_router(profile("admin", true), repo);
        for _ in 0..3 {
            let mut res = TestClient::get(format!("{BASE}/overview")).send(&service).await;
            assert_eq!(res.status_code, Some(StatusCode::OK));
            let body: Value = res.take_json().await.unwrap();
            assert_eq!(body["users"], 135);
            assert_eq!(body["users_by_plan"][0]["key"], "free");
            assert_eq!(body["users_by_plan"][1]["users"], 15);
            assert_eq!(body["routes"]["active"], 964);
            assert_eq!(body["routes"]["admin"], 2);
            assert_eq!(body["waiting_for_review"], 3);
        }
    }

    fn user(id: &str, blocked: bool) -> crate::domain::traits::AdminUser {
        crate::domain::traits::AdminUser {
            id: id.into(),
            email: format!("{id}@acme.com"),
            name: None,
            plan_id: uuid::Uuid::nil(),
            plan_key: "free".into(),
            plan_name: "Free".into(),
            grants: vec![crate::domain::traits::AdminGrant { key: "routes".into(), value: 500.into() }],
            created_at: Utc::now(),
            is_admin: false,
            blocked_at: blocked.then(Utc::now),
            blocked_reason: blocked.then(|| "spam campaign".into()),
            blocked_by: blocked.then(|| "admin".into()),
            blocked_by_email: blocked.then(|| "admin@shortas.com".into()),
            owned_workspaces: 1,
            routes: 40,
        }
    }

    #[tokio::test]
    async fn users_pass_search_and_the_blocked_filter() {
        let plan = uuid::Uuid::new_v4();
        let mut repo = MockAdminRepository::new();
        repo.expect_users()
            .withf(move |f| {
                f.q.as_deref() == Some("acme.com") && f.blocked == Some(true) && f.plan_id == Some(plan) && f.limit == 50
            })
            .returning(|_| Ok(Page { items: vec![user("spammer", true)], next_cursor: None }));
        let service = admin_router(profile("admin", true), repo);
        let mut res = TestClient::get(format!("{BASE}/users?q=acme.com&blocked=true&plan_id={plan}")).send(&service).await;
        assert_eq!(res.status_code, Some(StatusCode::OK));
        let body: Value = res.take_json().await.unwrap();
        assert_eq!(body["items"][0]["email"], "spammer@acme.com");
        assert_eq!(body["items"][0]["blocked_reason"], "spam campaign");
        assert_eq!(body["items"][0]["routes"], 40);
        assert_eq!(body["items"][0]["grants"], serde_json::json!([{ "key": "routes", "value": 500 }]));
        for bad in ["blocked=yes", "plan_id=free", "cursor=nope"] {
            let res = TestClient::get(format!("{BASE}/users?{bad}")).send(&service).await;
            assert_eq!(res.status_code, Some(StatusCode::BAD_REQUEST), "{bad}");
        }
    }

    #[tokio::test]
    async fn a_user_page_and_an_unknown_user() {
        let mut repo = MockAdminRepository::new();
        repo.expect_user().returning(|id| {
            Ok((id == "known").then(|| crate::domain::traits::AdminUserDetail { user: user("known", false), workspaces: vec![] }))
        });
        let service = admin_router(profile("admin", true), repo);
        let mut res = TestClient::get(format!("{BASE}/users/known")).send(&service).await;
        assert_eq!(res.status_code, Some(StatusCode::OK));
        let body: Value = res.take_json().await.unwrap();
        assert_eq!(body["id"], "known");
        assert_eq!(body["workspaces"], serde_json::json!([]));
        let res = TestClient::get(format!("{BASE}/users/unknown")).send(&service).await;
        assert_eq!(res.status_code, Some(StatusCode::NOT_FOUND));
    }

    #[tokio::test]
    async fn routes_pass_each_status_filter_and_the_owner() {
        for status in [EffectiveStatus::Active, EffectiveStatus::Safety, EffectiveStatus::Admin, EffectiveStatus::Plan] {
            let mut repo = MockAdminRepository::new();
            repo.expect_routes()
                .withf(move |f| f.status == Some(status) && f.owner_id.as_deref() == Some("u1") && f.threat.is_none())
                .times(1)
                .returning(|_| Ok(Page { items: vec![], next_cursor: None }));
            let service = admin_router(profile("admin", true), repo);
            let res = TestClient::get(format!("{BASE}/routes?status={}&owner_id=u1", status.as_str())).send(&service).await;
            assert_eq!(res.status_code, Some(StatusCode::OK), "{status:?}");
        }
        let mut repo = MockAdminRepository::new();
        repo.expect_routes()
            .withf(|f| f.threat.as_deref() == Some("MALWARE") && f.allowed == Some(true) && f.q.as_deref() == Some("sale") && matches!(f.domain, Some(DomainFilter::Id(_))))
            .returning(|_| Ok(Page { items: vec![], next_cursor: None }));
        let service = admin_router(profile("admin", true), repo);
        let res = TestClient::get(format!("{BASE}/routes?threat=MALWARE&allowed=true&q=sale&domain={}", uuid::Uuid::new_v4()))
            .send(&service)
            .await;
        assert_eq!(res.status_code, Some(StatusCode::OK));
        let mut repo = MockAdminRepository::new();
        repo.expect_routes()
            .withf(|f| f.domain == Some(DomainFilter::Name("go.acme.com".into())))
            .returning(|_| Ok(Page { items: vec![], next_cursor: None }));
        let service = admin_router(profile("admin", true), repo);
        let res = TestClient::get(format!("{BASE}/routes?domain=go.acme.com")).send(&service).await;
        assert_eq!(res.status_code, Some(StatusCode::OK));
        let workspace = uuid::Uuid::new_v4();
        let mut repo = MockAdminRepository::new();
        repo.expect_routes()
            .withf(move |f| f.workspace_id == Some(workspace) && f.status == Some(EffectiveStatus::Plan))
            .times(1)
            .returning(|_| Ok(Page { items: vec![], next_cursor: None }));
        let service = admin_router(profile("admin", true), repo);
        let res = TestClient::get(format!("{BASE}/routes?workspace_id={workspace}&status=plan")).send(&service).await;
        assert_eq!(res.status_code, Some(StatusCode::OK));
        for bad in ["status=blocked", "allowed=yes", "cursor=1_x", "workspace_id=marketing"] {
            let res = TestClient::get(format!("{BASE}/routes?{bad}")).send(&service).await;
            assert_eq!(res.status_code, Some(StatusCode::BAD_REQUEST), "{bad}");
        }
        let mut repo = MockAdminRepository::new();
        repo.expect_route().returning(|_| Ok(None));
        let service = admin_router(profile("admin", true), repo);
        let res = TestClient::get(format!("{BASE}/routes/{}", uuid::Uuid::new_v4())).send(&service).await;
        assert_eq!(res.status_code, Some(StatusCode::NOT_FOUND));
    }

    /// Every `/admin/*` endpoint, as documented, refuses a caller without the
    /// realm role `admin`: a plain user and the Admin of a workspace alike
    /// (workspace roles are not in the token).
    #[tokio::test]
    async fn every_admin_endpoint_refuses_non_admins() {
        let admin_routes =
            Router::new().push(super::super::plan_admin::plan_admin_controller()).push(admin_controller());
        let doc = salvo::oapi::OpenApi::new("t", "1").merge_router(&Router::with_path("api/v1").push(admin_routes));
        let doc: Value = serde_json::from_str(&doc.to_json().unwrap()).unwrap();
        let paths = doc["paths"].as_object().unwrap();
        let mut walked = 0;
        for caller in [profile("user", false), profile("workspace-admin", false)] {
            let routes =
                Router::new().push(super::super::plan_admin::plan_admin_controller()).push(admin_controller());
            let services = admin_services(MockAdminRepository::new(), unblocked_users(), "http://127.0.0.1:1");
            let service = Service::new(Router::with_path("api/v1").hoop(Inject { user: caller, services }).push(routes));
            for (path, methods) in paths {
                assert!(path.starts_with("/api/v1/admin/"), "{path}");
                let url = format!("http://localhost{}", path.replace("{key}", "mcp").replace("{user_id}", "u1"));
                let url = fill_params(&url);
                for method in methods.as_object().unwrap().keys() {
                    let req = match method.as_str() {
                        "get" => TestClient::get(&url),
                        "post" => TestClient::post(&url),
                        "put" => TestClient::put(&url),
                        "delete" => TestClient::delete(&url),
                        other => panic!("{other} {path}"),
                    };
                    let res = req.json(&serde_json::json!({ "reason": "x" })).send(&service).await;
                    assert_eq!(res.status_code, Some(StatusCode::FORBIDDEN), "{method} {path}");
                    walked += 1;
                }
            }
        }
        assert!(walked >= 2 * 15, "every endpoint was walked ({walked})");
    }

    /// Replaces each remaining `{param}` with a UUID.
    fn fill_params(url: &str) -> String {
        let mut out = String::new();
        let mut rest = url;
        while let Some(start) = rest.find('{') {
            let end = rest[start..].find('}').map(|e| start + e).unwrap();
            out.push_str(&rest[..start]);
            out.push_str(&uuid::Uuid::new_v4().to_string());
            rest = &rest[end + 1..];
        }
        out.push_str(rest);
        out
    }
}
