//! A small Shortas account for MCP tool tests, served over real `tools/call`
//! requests: mocked repositories, and a wiremock server standing in for the
//! click-router, click-aggregator, Elasticsearch and S3.
//!
//! "me" owns the personal workspace `personal` and is a plain Member of
//! `team`, which "boss" owns. "stranger" owns `other`, which "me" cannot see.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use chrono::Utc;
use salvo::prelude::*;
use salvo::test::{ResponseExt, TestClient};
use serde_json::{json, Value};
use uuid::Uuid;
use wiremock::MockServer;

use super::test_support::{jwt_auth, token, AUDIENCE, ISSUER};
use super::{mcp_routes, McpMount};
use crate::domain::entities::{
    ApiError, DomainVerificationStatus, EntitlementKey, EntitlementValue, Plan, ResourceUsage, Route, RouteDomain,
    RouteProperties, UserWorkspace, Workspace,
};
use crate::domain::traits::{
    MockCertificateRepository, MockClickCounter, MockConversionRepository, MockDomainRepository,
    MockInvitationRepository, MockNotificationRepository, MockOutboxRepository, MockPlanRepository,
    MockRouteRepository, MockTermsRepository, MockUserRepository, MockWorkspaceRepository, PaginatedResult, UserPlan,
};
use crate::infrastructure::email::MockEmailSender;
use crate::presentation::middleware::{AppState, AppStateMiddleware, RateLimiter, Repositories};
use crate::settings::{McpSettings, Settings};

pub const ME: &str = "me";
pub const BUCKET: &str = "route-images";
pub const DASHBOARD: &str = "https://app.example.com";

/// What the owners' plans allow and use. The same plan applies to every owner.
#[derive(Clone)]
pub struct Plans {
    pub routes_limit: Option<u64>,
    pub routes_used: u64,
    pub monthly_clicks_limit: Option<u64>,
    pub clicks_used: u64,
    pub conversions: bool,
    /// Whether the plan includes MCP access.
    pub mcp: bool,
}

impl Default for Plans {
    fn default() -> Self {
        Self { routes_limit: Some(500), routes_used: 40, monthly_clicks_limit: Some(10_000), clicks_used: 1_200, conversions: true, mcp: true }
    }
}

pub struct World {
    pub personal: Workspace,
    pub team: Workspace,
    pub other: Workspace,
    pub my_domain: RouteDomain,
    pub pending_domain: RouteDomain,
    pub boss_domain: RouteDomain,
    pub shared_domain: RouteDomain,
    pub stranger_domain: RouteDomain,
    pub my_link: Route,
    pub team_link: Route,
    pub stranger_link: Route,
    pub plans: Plans,
    /// Whether "me" has a personal workspace yet.
    pub set_up: bool,
    /// Whether a system admin blocked "me".
    pub blocked: bool,
    /// The version of the Terms users have to accept, which "me" has not.
    pub terms: Option<&'static str>,
    /// What the user directory was asked to store: id, email, name, admin.
    pub directory: Arc<Mutex<Vec<(String, String, Option<String>, bool)>>>,
    /// Routes the repository saved, by ID.
    pub saved: Arc<Mutex<HashMap<Uuid, Route>>>,
}

fn domain(name: &str, owner: &str, shared: bool, verified: bool) -> RouteDomain {
    let mut d = RouteDomain::new(name.into(), owner.into());
    d.is_shared = shared;
    if verified {
        d.verification_status = DomainVerificationStatus::Verified;
    }
    d
}

fn link(path: &str, dest: &str, domain: &RouteDomain, workspace: &Workspace, owner: &str) -> Route {
    let mut route = Route::new(
        "main".into(),
        path.into(),
        Some(dest.into()),
        RouteProperties {
            owner_id: Some(owner.into()),
            creator_id: Some(owner.into()),
            workspace_id: Some(workspace.id.to_string()),
            tags: Some(vec!["campaign".into()]),
            ..Default::default()
        },
    );
    route.domain_id = Some(domain.id);
    route
}

impl Default for World {
    fn default() -> Self {
        let personal = Workspace::new("Personal".into(), "System".into());
        let team = Workspace::new("Team".into(), "User".into());
        let other = Workspace::new("Personal".into(), "System".into());
        let my_domain = domain("go.me.test", ME, false, true);
        let pending_domain = domain("pending.me.test", ME, false, false);
        let boss_domain = domain("go.boss.test", "boss", false, true);
        let shared_domain = domain("shortas.space", "system", true, true);
        let stranger_domain = domain("go.stranger.test", "stranger", false, true);
        let my_link = link("spring", "https://me.test/spring-sale", &my_domain, &personal, ME);
        let team_link = link("launch", "https://boss.test/launch", &boss_domain, &team, "boss");
        let stranger_link = link("secret", "https://stranger.test/secret", &stranger_domain, &other, "stranger");
        Self {
            personal,
            team,
            other,
            my_domain,
            pending_domain,
            boss_domain,
            shared_domain,
            stranger_domain,
            my_link,
            team_link,
            stranger_link,
            plans: Plans::default(),
            set_up: true,
            blocked: false,
            terms: None,
            saved: Arc::default(),
            directory: Arc::default(),
        }
    }
}

impl World {
    fn workspaces_of(&self, user: &str) -> Vec<(Workspace, &'static str)> {
        let mut list = Vec::new();
        if user == ME {
            if self.set_up {
                list.push((self.personal.clone(), "Owner"));
            }
            list.push((self.team.clone(), "Member"));
        }
        if user == "boss" {
            list.push((self.team.clone(), "Owner"));
        }
        if user == "stranger" {
            list.push((self.other.clone(), "Owner"));
        }
        list
    }

    fn owner_of(&self, workspace: Uuid) -> Option<&'static str> {
        if workspace == self.personal.id && self.set_up {
            Some(ME)
        } else if workspace == self.team.id {
            Some("boss")
        } else if workspace == self.other.id {
            Some("stranger")
        } else {
            None
        }
    }

    pub fn routes(&self) -> Vec<Route> {
        let mut routes = vec![self.my_link.clone(), self.team_link.clone(), self.stranger_link.clone()];
        routes.extend(self.saved.lock().unwrap().values().cloned());
        routes
    }

    pub fn domains(&self) -> Vec<RouteDomain> {
        vec![
            self.my_domain.clone(),
            self.pending_domain.clone(),
            self.boss_domain.clone(),
            self.shared_domain.clone(),
            self.stranger_domain.clone(),
        ]
    }

    fn plan(&self) -> Plan {
        let p = &self.plans;
        Plan {
            id: Uuid::nil(),
            key: "free".into(),
            name: "Free".into(),
            price: None,
            is_default: true,
            entitlements: [
                (EntitlementKey::Routes, EntitlementValue::Limit(p.routes_limit)),
                (EntitlementKey::MonthlyClicks, EntitlementValue::Limit(p.monthly_clicks_limit)),
                (EntitlementKey::WorkspaceMembers, EntitlementValue::Limit(Some(3))),
                (EntitlementKey::Conversions, EntitlementValue::Flag(p.conversions)),
                (EntitlementKey::Mcp, EntitlementValue::Flag(p.mcp)),
            ]
            .into(),
            created_at: Utc::now(),
            updated_at: Utc::now(),
        }
    }

    fn workspace_repo(&self) -> MockWorkspaceRepository {
        let mut repo = MockWorkspaceRepository::new();
        let world = Arc::new(self.snapshot());
        let w = world.clone();
        repo.expect_list_by_user().returning(move |u| Ok(w.workspaces_of(u).into_iter().map(|(ws, _)| ws).collect()));
        let w = world.clone();
        repo.expect_list_memberships_by_user().returning(move |u| {
            Ok(w.workspaces_of(u).into_iter().map(|(ws, role)| UserWorkspace::new(u.into(), ws.id, role.into())).collect())
        });
        let w = world.clone();
        repo.expect_user_has_access().returning(move |ws, u| Ok(w.workspaces_of(u).iter().any(|(w, _)| w.id == ws)));
        let w = world.clone();
        repo.expect_get_membership().returning(move |ws, u| {
            Ok(w.workspaces_of(u).into_iter().find(|(w, _)| w.id == ws).map(|(w, role)| UserWorkspace::new(u.into(), w.id, role.into())))
        });
        let w = world.clone();
        repo.expect_get_owner_user_id().returning(move |ws| Ok(w.owner_of(ws).map(String::from)));
        let w = world.clone();
        repo.expect_get_by_id().returning(move |ws| {
            Ok([&w.personal, &w.team, &w.other].into_iter().find(|x| x.id == ws).cloned())
        });
        repo.expect_is_membership_suspended().returning(|_, _| Ok(false));
        repo
    }

    /// A copy without the shared saved-routes store, for mock closures.
    fn snapshot(&self) -> World {
        World {
            personal: self.personal.clone(),
            team: self.team.clone(),
            other: self.other.clone(),
            my_domain: self.my_domain.clone(),
            pending_domain: self.pending_domain.clone(),
            boss_domain: self.boss_domain.clone(),
            shared_domain: self.shared_domain.clone(),
            stranger_domain: self.stranger_domain.clone(),
            my_link: self.my_link.clone(),
            team_link: self.team_link.clone(),
            stranger_link: self.stranger_link.clone(),
            plans: self.plans.clone(),
            set_up: self.set_up,
            blocked: self.blocked,
            terms: self.terms,
            saved: self.saved.clone(),
            directory: self.directory.clone(),
        }
    }

    fn route_repo(&self) -> MockRouteRepository {
        let mut repo = MockRouteRepository::new();
        let world = Arc::new(self.snapshot());
        let w = world.clone();
        repo.expect_get_by_id().returning(move |id| Ok(w.routes().into_iter().find(|r| r.id == id)));
        let w = world.clone();
        repo.expect_list().returning(move |page, size, f| {
            let matches: Vec<Route> = w
                .routes()
                .into_iter()
                .filter(|r| f.workspace_id.is_none() || r.properties.workspace_id == f.workspace_id)
                .filter(|r| f.owner_id.is_none() || r.properties.owner_id == f.owner_id)
                .filter(|r| f.status.as_deref().is_none_or(|s| r.status.as_str() == s))
                .filter(|r| {
                    f.search.as_deref().is_none_or(|q| r.link.contains(q) || r.dest.as_deref().unwrap_or("").contains(q))
                })
                .collect();
            let total = matches.len() as i64;
            let items = matches.into_iter().skip(((page - 1) * size) as usize).take(size as usize).collect();
            Ok(PaginatedResult::new(items, total, page, size))
        });
        let w = world.clone();
        repo.expect_link_exists()
            .returning(move |d, l| Ok(w.routes().iter().any(|r| r.domain_id == Some(d) && r.link == l)));
        let w = world.clone();
        repo.expect_find_existing_links().returning(move |d, links| {
            Ok(w.routes().into_iter().filter(|r| r.domain_id == Some(d) && links.contains(&r.link)).map(|r| r.link).collect())
        });
        let w = world.clone();
        repo.expect_create().returning(move |route, limit| {
            if limit.is_some_and(|l| w.plans.routes_used >= l) {
                return Err(ApiError::upgrade_required("routes", json!(limit), Some(w.plans.routes_used)));
            }
            w.saved.lock().unwrap().insert(route.id, route.clone());
            Ok(route.clone())
        });
        let w = world.clone();
        repo.expect_bulk_create().returning(move |routes, limits| {
            for (owner, limit) in limits {
                let adding = routes.iter().filter(|r| r.properties.owner_id.as_deref() == Some(owner.as_str())).count() as u64;
                if limit.is_some_and(|l| w.plans.routes_used + adding > l) {
                    return Err(ApiError::upgrade_required("routes", json!(limit), Some(w.plans.routes_used)));
                }
            }
            let mut saved = w.saved.lock().unwrap();
            for r in routes {
                saved.insert(r.id, r.clone());
            }
            Ok(routes.to_vec())
        });
        let w = world.clone();
        repo.expect_update().returning(move |route| {
            w.saved.lock().unwrap().insert(route.id, route.clone());
            Ok(route.clone())
        });
        repo.expect_count_by_domain().returning(|_| Ok(10));
        repo.expect_mark_coverage_sent().returning(|_, _| Ok(None));
        let w = world.clone();
        repo.expect_get_route_info_by_ids().returning(move |ids| {
            let names: HashMap<Uuid, String> = w.domains().into_iter().map(|d| (d.id, d.name)).collect();
            Ok(w.routes()
                .into_iter()
                .filter(|r| ids.contains(&r.id))
                .map(|r| crate::domain::traits::RouteInfo { id: r.id, domain_name: r.domain_id.and_then(|d| names.get(&d).cloned()), link: r.link })
                .collect())
        });
        repo
    }

    fn domain_repo(&self) -> MockDomainRepository {
        let mut repo = MockDomainRepository::new();
        let domains = self.domains();
        let d = domains.clone();
        repo.expect_get_by_ids().returning(move |ids| Ok(d.iter().filter(|x| ids.contains(&x.id)).cloned().collect()));
        let d = domains.clone();
        repo.expect_get_by_id().returning(move |id| Ok(d.iter().find(|x| x.id == id).cloned()));
        let d = domains.clone();
        repo.expect_list_by_owner()
            .returning(move |o| Ok(d.iter().filter(|x| x.owner_id == o && !x.is_shared).cloned().collect()));
        let d = domains;
        repo.expect_list_shared().returning(move || Ok(d.iter().filter(|x| x.is_shared).cloned().collect()));
        repo
    }

    fn plan_repo(&self) -> MockPlanRepository {
        let mut repo = MockPlanRepository::new();
        let plan = self.plan();
        let p = plan.clone();
        repo.expect_user_plan().returning(move |_| Ok(Some(UserPlan { plan: p.clone(), grants: vec![] })));
        let p = plan;
        repo.expect_default_plan().returning(move || Ok(p.clone()));
        let used = self.plans.routes_used;
        repo.expect_route_usage().returning(move |_| Ok(ResourceUsage { used, suspended: 0 }));
        repo.expect_member_usage().returning(|_| Ok(ResourceUsage { used: 1, suspended: 0 }));
        repo.expect_domain_usage().returning(|_| Ok(ResourceUsage::default()));
        repo.expect_workspace_usage().returning(|_| Ok(ResourceUsage::default()));
        repo
    }

    pub async fn app_state(&self, server: &MockServer) -> AppState {
        let mut settings = Settings::default();
        settings.click_router.base_url = server.uri();
        settings.click_aggregator.base_url = server.uri();
        settings.route_verifier.base_url = server.uri();
        settings.domain_verifier.base_url = server.uri();
        settings.elasticsearch.url = server.uri();
        settings.minio.endpoint = Some(server.uri());
        settings.minio.public_endpoint = Some("http://files.test".into());
        settings.minio.access_key = Some("test".into());
        settings.minio.secret_key = Some("test".into());
        settings.minio.bucket = BUCKET.into();
        settings.terms.version = self.terms.unwrap_or_default().into();
        settings.email.dashboard_base_url = DASHBOARD.into();

        let mut users = MockUserRepository::new();
        let directory = self.directory.clone();
        users.expect_upsert().returning(move |id, email, name, admin| {
            directory.lock().unwrap().push((id.into(), email.into(), name.map(Into::into), admin));
            Err(ApiError::internal("not stored in tests"))
        });
        let blocked = self.blocked;
        users.expect_is_blocked().returning(move |id| Ok(blocked && id == ME));
        let mut terms = MockTermsRepository::new();
        terms.expect_accepted_versions().returning(|_| Ok(vec![]));
        terms.expect_accept().returning(|_, _| Ok(()));
        let mut outbox = MockOutboxRepository::new();
        outbox.expect_create().returning(|m| Ok(m.clone()));
        let mut conversions = MockConversionRepository::new();
        conversions.expect_list().returning(|_| Ok(vec![]));
        let mut clicks = MockClickCounter::new();
        let used = self.plans.clicks_used;
        clicks.expect_clicks_between().returning(move |_, _, _| Ok(used));

        let repos = Repositories {
            route: Arc::new(self.route_repo()),
            domain: Arc::new(self.domain_repo()),
            workspace: Arc::new(self.workspace_repo()),
            certificate: Arc::new(MockCertificateRepository::new()),
            outbox: Arc::new(outbox),
            user: Arc::new(users),
            invitation: Arc::new(MockInvitationRepository::new()),
            notification: Arc::new(MockNotificationRepository::new()),
            plan: Arc::new(self.plan_repo()),
            conversion: Arc::new(conversions),
            subscription: Arc::new(crate::domain::traits::MockSubscriptionRepository::new()),
            admin: Arc::new(crate::domain::traits::MockAdminRepository::new()),
            route_safety: Arc::new(crate::domain::traits::MockRouteSafetyRepository::new()),
            terms: Arc::new(terms),
        };
        AppState::assemble(settings, repos, Arc::new(MockEmailSender::new()), Some(Arc::new(clicks)))
            .await
            .expect("test app state")
    }

    /// The `/mcp` service over this world, signed in as "me".
    pub async fn service(&self, server: &MockServer) -> Mcp {
        let mount = McpMount {
            settings: McpSettings { enabled: true, resource_url: "http://localhost/mcp".into(), ..Default::default() },
            issuer: ISSUER.into(),
            jwt_auth: jwt_auth(),
            rate_limiter: RateLimiter::new(),
        };
        let app = self.app_state(server).await;
        Mcp(Service::new(Router::new().hoop(AppStateMiddleware::new(app)).push(mcp_routes(mount))))
    }
}

pub struct Mcp(pub Service);

/// A tool result: whether it is an error, and its structured content.
#[derive(Debug)]
pub struct Called {
    pub is_error: bool,
    pub body: Value,
}

impl Called {
    pub fn ok(self) -> Value {
        assert!(!self.is_error, "expected success, got {}", self.body);
        self.body
    }

    pub fn err(self) -> Value {
        assert!(self.is_error, "expected a tool error, got {}", self.body);
        self.body
    }

    pub fn code(self) -> String {
        self.err()["code"].as_str().unwrap_or_default().to_string()
    }
}

impl Mcp {
    async fn rpc(&self, method: &str, params: Value) -> Value {
        let mut res = TestClient::post("http://localhost/mcp")
            .add_header("accept", "application/json, text/event-stream", true)
            .add_header("mcp-protocol-version", "2025-06-18", true)
            .bearer_auth(token(ME, AUDIENCE, 300))
            .json(&json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": params }))
            .send(&self.0)
            .await;
        let body: Value = res.take_json().await.expect("JSON-RPC response");
        assert!(body.get("error").is_none(), "protocol error: {body}");
        body["result"].clone()
    }

    /// A `tools/call` as an HTTP exchange: its status and body, for requests
    /// refused before they reach the MCP server.
    pub async fn http_call(&self, tool: &str, args: Value) -> (u16, Value) {
        let mut res = TestClient::post("http://localhost/mcp")
            .add_header("accept", "application/json, text/event-stream", true)
            .add_header("mcp-protocol-version", "2025-06-18", true)
            .bearer_auth(token(ME, AUDIENCE, 300))
            .json(&json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": tool, "arguments": args } }))
            .send(&self.0)
            .await;
        let status = res.status_code.map(|s| s.as_u16()).unwrap_or_default();
        (status, res.take_json().await.unwrap_or(Value::Null))
    }

    pub async fn call(&self, tool: &str, args: Value) -> Called {
        let result = self.rpc("tools/call", json!({ "name": tool, "arguments": args })).await;
        Called {
            is_error: result["isError"].as_bool().unwrap_or(false),
            body: result.get("structuredContent").cloned().unwrap_or(result),
        }
    }

    pub async fn tools(&self) -> Vec<Value> {
        self.rpc("tools/list", json!({})).await["tools"].as_array().cloned().unwrap_or_default()
    }
}
