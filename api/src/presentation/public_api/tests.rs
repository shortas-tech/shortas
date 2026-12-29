//! The public API over real requests, against [`World`]. "me" owns
//! `personal`; keys are mine for that workspace unless a test says otherwise.

use std::io::Write;
use std::sync::{Arc, Mutex};

use chrono::{Duration, Utc};
use serde_json::{json, Value};
use uuid::Uuid;
use wiremock::matchers::{method, path, path_regex, query_param, query_param_is_missing};
use wiremock::{Mock, MockServer, ResponseTemplate};

use super::{requests, BASE};
use crate::domain::entities::conversion::tests::definition;
use crate::domain::entities::{BlockedReason, Conversion, RouteStatus, RoutingPolicy};
use crate::presentation::mcp::test_world::{as_user, Answered, Api, World, DASHBOARD, ME};
use crate::presentation::middleware::{RateLimitConfig, RateLimiter};

/// Stands in for the services behind the API; the click-router accepts all.
async fn server() -> MockServer {
    let server = MockServer::start().await;
    Mock::given(path_regex("^/v1/routes/.+$")).respond_with(ResponseTemplate::new(200)).mount(&server).await;
    server
}

/// The API over `world`, and a key of mine that can write in `personal`.
async fn setup(world: &World) -> (Api, String, MockServer) {
    let server = server().await;
    (world.api(&server).await, world.key(ME, &world.personal, true).1, server)
}

fn url(path: &str) -> String {
    format!("{BASE}{path}")
}

fn unchanged(world: &World) -> bool {
    world.saved.lock().unwrap().is_empty() && world.deleted.lock().unwrap().is_empty()
}

fn ids(body: &Value) -> Vec<String> {
    body["data"].as_array().unwrap().iter().map(|v| v["id"].as_str().unwrap().to_string()).collect()
}

fn conversion_in(workspace: Uuid) -> Conversion {
    Conversion::new(workspace, definition(), ME.into()).0
}

// Keys ----------------------------------------------------------------------

#[tokio::test]
async fn every_bad_key_gets_the_same_answer() {
    let world = World::default();
    let (api, good, _server) = setup(&world).await;
    let (expired, expired_key) = world.key(ME, &world.personal, true);
    let (revoked, revoked_key) = world.key(ME, &world.personal, true);
    {
        let mut keys = world.keys.0.lock().unwrap();
        keys.get_mut(&expired.id).unwrap().expires_at = Some(Utc::now() - Duration::seconds(1));
        keys.remove(&revoked.id);
    }
    let wrong_secret = format!("{}{}", &good[..good.len() - 4], "AAAA");
    let mut answers = Vec::new();
    for bad in [expired_key, revoked_key, wrong_secret, "shortas_x".into(), as_user(ME), String::new()] {
        answers.push(api.get(&url("/routes"), &bad).await.refused(401, "API_KEY_INVALID"));
    }
    assert!(answers.iter().all(|a| *a == answers[0]), "{answers:?}");
    api.get(&url("/routes"), &good).await.expect(200);
}

#[tokio::test]
async fn a_blocked_creator_is_suspended() {
    let world = World { blocked: true, ..Default::default() };
    let (api, key, _server) = setup(&world).await;
    api.get(&url("/routes"), &key).await.refused(403, "ACCOUNT_SUSPENDED");
}

#[tokio::test]
async fn new_terms_stop_keys_until_they_are_accepted() {
    let world = World { terms: Some("2027-01-15"), ..Default::default() };
    let server = server().await;
    let (api, app) = world.api_with(&server, RateLimiter::new(), RateLimiter::new()).await;
    let key = world.key(ME, &world.personal, true).1;
    let body = api.get(&url("/routes"), &key).await.refused(403, "TERMS_NOT_ACCEPTED");
    assert!(body["message"].as_str().unwrap().contains(DASHBOARD));
    app.terms.accept(ME, "2027-01-15").await.unwrap();
    api.get(&url("/routes"), &key).await.expect(200);
}

#[tokio::test]
async fn keys_of_people_who_are_not_members_are_invalid() {
    let world = World::default();
    let (api, _, _server) = setup(&world).await;
    let key = world.key(ME, &world.team, true).1;
    api.get(&url("/routes"), &key).await.expect(200);
    *world.team_role.lock().unwrap() = None;
    api.get(&url("/routes"), &key).await.refused(401, "API_KEY_INVALID");
}

#[tokio::test]
async fn a_membership_suspended_by_plan_is_upgrade_required() {
    let world = World { membership_suspended: true, ..Default::default() };
    *world.team_role.lock().unwrap() = None;
    let (api, _, _server) = setup(&world).await;
    let body = api.get(&url("/routes"), &world.key(ME, &world.team, true).1).await.refused(402, "UPGRADE_REQUIRED");
    assert_eq!(body["entitlement"]["key"], "workspace_members");
}

#[tokio::test]
async fn the_owners_plan_decides_and_keys_survive_a_downgrade() {
    let world = World::default();
    let (api, mine, _server) = setup(&world).await;
    let team = world.key(ME, &world.team, false).1;

    // My own plan doesn't matter in someone else's workspace.
    world.without_api.lock().unwrap().insert(ME);
    api.get(&url("/routes"), &team).await.expect(200);
    let body = api.get(&url("/routes"), &mine).await.refused(402, "UPGRADE_REQUIRED");
    assert_eq!(body["entitlement"]["key"], "api");

    world.without_api.lock().unwrap().insert("boss");
    api.get(&url("/routes"), &team).await.refused(402, "UPGRADE_REQUIRED");
    world.without_api.lock().unwrap().clear();
    api.get(&url("/routes"), &team).await.expect(200);
    api.get(&url("/routes"), &mine).await.expect(200);
}

#[tokio::test]
async fn a_read_only_key_changes_nothing() {
    let world = World::default();
    let (api, _, _server) = setup(&world).await;
    let key = world.key(ME, &world.personal, false).1;
    let link = json!({ "destination": "https://me.test/x", "domain": "go.me.test" });
    let mut writes = 0;
    for request in requests() {
        let path = url(&request.path.replace("{id}", &world.my_link.id.to_string()).replace("{breakdown}", "devices"));
        if request.method == "GET" {
            continue;
        }
        writes += 1;
        api.send(request.method, &path, &key, Some(link.clone())).await.refused(403, "API_KEY_READ_ONLY");
    }
    assert_eq!(writes, 4);
    assert!(unchanged(&world));
    api.get(&url("/routes"), &key).await.expect(200);
}

#[tokio::test]
async fn a_key_never_allows_more_than_its_creators_role() {
    let world = World::default();
    *world.team_role.lock().unwrap() = Some("Admin");
    let (api, _, _server) = setup(&world).await;
    let key = world.key(ME, &world.team, true).1;
    let link = url(&format!("/routes/{}", world.team_link.id));
    let change = json!({ "tags": ["x"] });
    api.send("PATCH", &link, &key, Some(change.clone())).await.expect(200);
    *world.team_role.lock().unwrap() = Some("Member");
    api.send("PATCH", &link, &key, Some(json!({ "tags": ["y"] }))).await.refused(403, "FORBIDDEN");
    assert_eq!(api.get(&link, &key).await.expect(200)["tags"], json!(["x"]));
}

#[tokio::test]
async fn use_is_noted_and_the_directory_is_left_alone() {
    let world = World::default();
    let (api, _, _server) = setup(&world).await;
    let (stored, key) = world.key(ME, &world.personal, true);
    api.get(&url("/routes"), &key).await.expect(200);
    assert!(world.keys.0.lock().unwrap()[&stored.id].last_used_at.is_some());
    // It stores whether someone is an administrator, which a key can't know.
    assert!(world.directory.lock().unwrap().is_empty());
}

#[derive(Clone, Default)]
struct Captured(Arc<Mutex<Vec<u8>>>);

impl Write for Captured {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(buf);
        Ok(buf.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[tokio::test]
async fn logs_have_the_keys_id_and_never_the_key() {
    let captured = Captured::default();
    let writer = captured.clone();
    let log_to = |writer: Captured| {
        tracing_subscriber::fmt().with_max_level(tracing::Level::TRACE).with_writer(move || writer.clone()).with_ansi(false).finish()
    };
    // With a single subscriber, tracing remembers for other tests' threads,
    // which have none, that nobody listens to a log line. A second avoids it.
    let _second = tracing::Dispatch::new(log_to(Captured::default()));
    let _guard = tracing::subscriber::set_default(log_to(writer));

    let world = World::default();
    let (api, _, _server) = setup(&world).await;
    let (stored, key) = world.key(ME, &world.personal, true);
    let secret = key.rsplit('_').next().unwrap();
    api.get(&url("/routes"), &key).await.expect(200);
    api.get("/api/v1/user/me", &key).await.expect(401);
    api.get("/mcp", &key).await.expect(401);
    world.keys.0.lock().unwrap().clear();
    api.get(&url("/routes"), &key).await.expect(401);

    let log = String::from_utf8(captured.0.lock().unwrap().clone()).unwrap();
    assert!(log.contains(&stored.id), "{log}");
    // The test's own HTTP client may log what it sends; the API must not.
    let leaks: Vec<&str> = log.lines().filter(|l| l.contains(secret)).collect();
    assert!(leaks.is_empty(), "{leaks:#?}");
}

/// The same workspace's routes in the dashboard's API.
fn dashboard_routes(world: &World) -> String {
    format!("/api/v1/workspaces/{}/routes", world.personal.id)
}

#[tokio::test]
async fn keys_work_only_here_and_users_tokens_do_not() {
    let world = World::default();
    let (api, key, _server) = setup(&world).await;
    for path in ["/api/v1/users/search?q=a", &dashboard_routes(&world), "/api/v1/admin/overview", "/api/v1/admin/users"] {
        let body = api.get(path, &key).await.refused(401, "UNAUTHORIZED");
        assert!(body["message"].as_str().unwrap().contains("public API"), "{path}: {body}");
    }
    let mcp = |bearer: String| {
        let api = &api;
        async move { api.send("POST", "/mcp", &bearer, Some(json!({}))).await }
    };
    let (with_key, with_nonsense) = (mcp(key).await, mcp("nonsense".into()).await);
    assert_eq!((with_key.status, with_key.headers.get("www-authenticate").is_some()), (401, true));
    assert_eq!(with_key.body, with_nonsense.body);
    api.get(&url("/routes"), &as_user(ME)).await.refused(401, "API_KEY_INVALID");
}

/// The headers that tell browsers what web pages of other sites may do.
fn cors(answered: &Answered) -> Vec<(&str, &str)> {
    let mut found: Vec<_> = answered
        .headers
        .iter()
        .filter(|(name, _)| name.as_str().starts_with("access-control-"))
        .map(|(name, value)| (name.as_str(), value.to_str().unwrap()))
        .collect();
    found.sort();
    found
}

const EXPOSED: (&str, &str) = ("access-control-expose-headers", "Retry-After, X-RateLimit-Limit, X-RateLimit-Remaining");
const ANY_SITE: (&str, &str) = ("access-control-allow-origin", "*");

#[tokio::test]
async fn web_pages_can_read_every_answer() {
    let world = World::default();
    let server = server().await;
    // The three requests with a good key, then none for a long time.
    let small = RateLimiter::with_config(RateLimitConfig { max_requests: 1, window_seconds: 600, burst: 3 });
    let (api, _) = world.api_with(&server, RateLimiter::new(), small).await;
    let key = world.key(ME, &world.personal, true).1;
    let requests = [
        ("/routes", key.as_str(), 200),
        ("/routes?serach=x", &key, 400),
        ("/clicks", &key, 404),
        ("/routes", &key, 429),
        ("/routes", "", 401),
    ];
    for (path, key, status) in requests {
        let answered = api.get(&url(path), key).await;
        assert_eq!(answered.status, status, "{path}");
        // Nothing else, above all no permission to send cookies.
        assert_eq!(cors(&answered), [ANY_SITE, EXPOSED], "{path} {status}");
        assert!(answered.headers.contains_key("x-content-type-options"), "{path} {status}");
        assert_eq!(answered.headers.contains_key("retry-after"), status == 429);
    }
}

#[tokio::test]
async fn a_browsers_question_needs_no_key_and_costs_nothing() {
    let world = World::default();
    let server = server().await;
    let one = RateLimiter::with_config(RateLimitConfig { max_requests: 1, window_seconds: 600, burst: 1 });
    let (api, _) = world.api_with(&server, RateLimiter::new(), one).await;
    let key = world.key(ME, &world.personal, true).1;
    for request in requests() {
        let path = url(&request.path.replace("{id}", &world.my_link.id.to_string()).replace("{breakdown}", "devices"));
        for bearer in ["", key.as_str()] {
            let answered = api.send("OPTIONS", &path, bearer, None).await;
            assert_eq!(answered.status, 204, "{path}");
            let expected = [
                ("access-control-allow-headers", "Authorization, Content-Type"),
                ("access-control-allow-methods", "GET, POST, PATCH, DELETE"),
                ANY_SITE,
                EXPOSED,
                ("access-control-max-age", "86400"),
            ];
            assert_eq!(cors(&answered), expected, "{path}");
        }
        assert!("GET, POST, PATCH, DELETE".contains(request.method), "{} is not allowed", request.method);
    }
    assert!(unchanged(&world));
    api.get(&url("/routes"), &key).await.expect(200);
}

/// The public API is open to web pages by its own rules. These are the ones
/// of the dashboard's API and the MCP server, which it must not change.
#[tokio::test]
async fn other_parts_keep_their_rules_for_browsers() {
    let world = World::default();
    let (api, _, _server) = setup(&world).await;
    let theirs = [
        ("access-control-allow-headers", "Authorization, Content-Type, Accept, Origin, X-Requested-With"),
        ("access-control-allow-methods", "GET, POST, PUT, DELETE, PATCH, OPTIONS, HEAD"),
        ANY_SITE,
    ];
    assert_eq!(cors(&api.get(&dashboard_routes(&world), &as_user(ME)).await), theirs);
    assert_eq!(cors(&api.send("POST", "/mcp", "", Some(json!({}))).await), theirs);
}

#[tokio::test]
async fn unknown_requests_and_parameters_are_refused() {
    let world = World::default();
    let (api, key, _server) = setup(&world).await;
    for (verb, path) in [("GET", "/clicks"), ("POST", "/stats/summary"), ("DELETE", "/routes"), ("GET", "")] {
        api.send(verb, &url(path), &key, None).await.refused(404, "NOT_FOUND");
    }
    let body = api.get(&url("/routes?serach=x"), &key).await.refused(400, "VALIDATION_ERROR");
    assert!(body["message"].as_str().unwrap().contains("'serach'"), "{body}");
    for bad in ["page=0", "page=x", "page_size=101", "status=paused", "pageSize=10"] {
        api.get(&url(&format!("/routes?{bad}")), &key).await.refused(400, "VALIDATION_ERROR");
    }
}

// Workspace -----------------------------------------------------------------

/// Every request that takes an ID, with IDs of `team`, where I am an Admin
/// and could open them in the dashboard.
#[tokio::test]
async fn no_request_reaches_another_workspace() {
    let mut world = World::default();
    let theirs = conversion_in(world.team.id);
    let mine = conversion_in(world.personal.id);
    world.conversions = vec![theirs.clone(), mine.clone()];
    *world.team_role.lock().unwrap() = Some("Admin");
    let (api, key, server) = setup(&world).await;
    let team_key = world.key(ME, &world.team, true).1;
    let (link, conversion, own) = (world.team_link.id, theirs.id, mine.id);

    for request in requests() {
        let in_path = request.path.contains("{id}");
        let in_query = request.query.contains(&"route_id");
        if !in_path && !in_query {
            continue;
        }
        let mut cases: Vec<(String, Option<Value>)> = Vec::new();
        match (request.method, request.path) {
            ("GET" | "DELETE", "/routes/{id}") => cases.push((format!("/routes/{link}"), None)),
            ("PATCH", "/routes/{id}") => cases.push((format!("/routes/{link}"), Some(json!({ "tags": ["mine now"] })))),
            ("GET", "/stats/summary") => cases.push((format!("/stats/summary?route_id={link}"), None)),
            ("GET", "/stats/{breakdown}") => {
                for kind in ["geographic", "devices", "browsers", "sources", "route-performance"] {
                    cases.push((format!("/stats/{kind}?route_id={link}"), None));
                }
            }
            ("GET", "/conversions/{id}") => cases.push((format!("/conversions/{conversion}"), None)),
            ("GET", "/conversions/{id}/stats/summary") => {
                cases.push((format!("/conversions/{conversion}/stats/summary"), None));
                cases.push((format!("/conversions/{own}/stats/summary?route_id={link}"), None));
            }
            (method, path) => panic!("{method} {path} takes an ID but has no case here"),
        }
        for (path, body) in cases {
            api.send(request.method, &url(&path), &key, body).await.refused(404, "NOT_FOUND");
        }
    }
    assert!(unchanged(&world));
    let asked = server.received_requests().await.unwrap();
    assert!(asked.iter().all(|r| !r.url.as_str().contains(&link.to_string())), "nothing was asked about the link");
    // The IDs are real: a key of that workspace finds them.
    api.get(&url(&format!("/routes/{link}")), &team_key).await.expect(200);
    api.get(&url(&format!("/conversions/{conversion}")), &team_key).await.expect(200);
}

#[tokio::test]
async fn the_workspace_shows_limits_and_usage() {
    let world = World::default();
    let (api, key, _server) = setup(&world).await;
    let body = api.get(&url("/workspace"), &key).await.expect(200);
    assert_eq!((&body["id"], &body["name"]), (&json!(world.personal.id), &json!("Personal")));
    assert_eq!(body["limits"]["routes"], json!({ "limit": 500, "used": 40 }));
    assert_eq!(body["limits"]["monthly_clicks"]["used"], 1_200);
    assert_eq!(body["features"]["conversions"], true);
}

#[tokio::test]
async fn an_admins_key_lists_the_owners_domains_not_their_own() {
    let world = World::default();
    *world.team_role.lock().unwrap() = Some("Admin");
    let (api, _, _server) = setup(&world).await;
    let body = api.get(&url("/domains"), &world.key(ME, &world.team, true).1).await.expect(200);
    assert_eq!(
        body["data"],
        json!([{ "domain": "go.boss.test", "shared": false }, { "domain": "shortas.space", "shared": true }])
    );
    assert_eq!(body["pagination"], json!({ "page": 1, "page_size": 20, "total": 2, "pages": 1 }));
}

// Links ---------------------------------------------------------------------

#[tokio::test]
async fn links_are_listed_searched_and_paged() {
    let world = World::default();
    for i in 0..3 {
        let mut extra = world.my_link.clone();
        (extra.id, extra.link) = (Uuid::new_v4(), format!("extra{i}"));
        world.saved.lock().unwrap().insert(extra.id, extra);
    }
    let (api, key, _server) = setup(&world).await;
    let all = api.get(&url("/routes"), &key).await.expect(200);
    assert_eq!(ids(&all).len(), 4);
    let found = api.get(&url("/routes?search=spring-sale&page_size=3&page=2"), &key).await.expect(200);
    assert_eq!(found["pagination"], json!({ "page": 2, "page_size": 3, "total": 4, "pages": 2 }));
    assert_eq!(ids(&found).len(), 1);
    let by_path = api.get(&url("/routes?search=extra1"), &key).await.expect(200);
    assert_eq!(by_path["data"][0]["short_url"], "https://go.me.test/extra1");
    assert_eq!(ids(&api.get(&url("/routes?status=blocked"), &key).await.expect(200)).len(), 0);
}

#[tokio::test]
async fn a_link_has_the_documented_fields() {
    let mut world = World::default();
    let id = world.my_link.id;
    let (api, key, _server) = setup(&world).await;
    let link = api.get(&url(&format!("/routes/{id}")), &key).await.expect(200);
    assert_eq!(
        link,
        json!({
            "id": id, "short_url": "https://go.me.test/spring", "domain": "go.me.test", "path": "spring",
            "destination": "https://me.test/spring-sale", "tags": ["campaign"], "rules": [],
            "status": "active", "suspended_by_plan": false,
        })
    );
    world.my_link.status = RouteStatus::Blocked(BlockedReason::Unknown);
    let (api, key, _server) = setup(&world).await;
    assert_eq!(api.get(&url(&format!("/routes/{id}")), &key).await.expect(200)["status"], "blocked");
}

#[tokio::test]
async fn the_smallest_request_creates_a_link_with_a_generated_path() {
    let world = World::default();
    let (api, key, server) = setup(&world).await;
    let new = json!({ "destination": "https://me.test/new", "domain": "GO.me.test" });
    let link = api.send("POST", &url("/routes"), &key, Some(new)).await.expect(201);
    let path = link["path"].as_str().unwrap();
    assert!(!path.is_empty());
    assert_eq!(link["short_url"], format!("https://go.me.test/{path}"));
    let sent = server.received_requests().await.unwrap().iter().filter(|r| r.method.as_str() == "PUT").count();
    assert_eq!(sent, 1, "sent to the click-router");
}

#[tokio::test]
async fn a_new_link_is_in_the_keys_workspace_and_belongs_to_its_owner() {
    let world = World::default();
    *world.team_role.lock().unwrap() = Some("Admin");
    let (api, _, _server) = setup(&world).await;
    let key = world.key(ME, &world.team, true).1;
    let new = json!({
        "destination": "https://boss.test/sale", "domain": "go.boss.test", "path": "Sale", "tags": [" q4 ", ""],
        "rules": [{ "countries": ["de"], "days_of_week": ["monday"], "destination": "https://boss.test/de" }],
    });
    let link = api.send("POST", &url("/routes"), &key, Some(new)).await.expect(201);
    assert_eq!((&link["path"], &link["tags"]), (&json!("sale"), &json!(["q4"])));
    assert_eq!(link["rules"], json!([{ "destination": "https://boss.test/de", "countries": ["DE"], "days_of_week": ["monday"] }]));
    let saved = world.saved.lock().unwrap();
    let route = saved.values().next().unwrap();
    assert_eq!(route.properties.workspace_id, world.team.id);
    assert_eq!(route.properties.owner_id.as_deref(), Some("boss"));
    assert_eq!(route.properties.creator_id.as_deref(), Some(ME));
}

#[tokio::test]
async fn links_that_cannot_be_created_are_refused() {
    let mut world = World::default();
    let (api, key, _server) = setup(&world).await;
    let create = |body: Value| {
        let (api, key) = (&api, &key);
        async move { api.send("POST", &url("/routes"), key, Some(body)).await }
    };
    let link = |extra: Value| {
        let mut body = json!({ "destination": "https://me.test/x", "domain": "go.me.test" });
        body.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
        body
    };
    create(link(json!({ "path": "spring" }))).await.refused(409, "CONFLICT");

    // A domain of someone else is answered like one that doesn't exist.
    let theirs = create(link(json!({ "domain": "go.stranger.test" }))).await.refused(404, "NOT_FOUND");
    let missing = create(link(json!({ "domain": "go.nobody.test" }))).await.refused(404, "NOT_FOUND");
    let text = |b: &Value| b["message"].as_str().unwrap().replace("go.stranger.test", "X").replace("go.nobody.test", "X");
    assert_eq!(text(&theirs), text(&missing));

    for (body, named) in [
        (json!({ "destinaton": "https://me.test/x", "domain": "go.me.test" }), "`destinaton`"),
        (link(json!({ "workspace_id": world.team.id })), "`workspace_id`"),
        (link(json!({ "rules": [{ "destination": "https://me.test/de", "contries": ["DE"] }] })), "`contries`"),
        (link(json!({ "rules": [{ "destination": "https://me.test/de" }] })), "operating_systems"),
        (link(json!({ "rules": [{ "destination": "https://me.test/de", "days_of_week": [] }] })), "days_of_week is empty"),
        (link(json!({ "rules": [{ "destination": "https://me.test/de", "daysOfWeek": ["monday"] }] })), "`daysOfWeek`"),
        (link(json!({ "destination": "me.test" })), "Invalid destination"),
        (link(json!({ "path": "a b" })), "Invalid path"),
        (json!({ "destination": "https://me.test/x" }), "`domain`"),
    ] {
        let answer = create(body).await.refused(400, "VALIDATION_ERROR");
        assert!(answer["message"].as_str().unwrap().contains(named), "{named}: {answer}");
    }
    assert!(unchanged(&world));

    world.plans.routes_used = 500;
    let (api, key, _server) = setup(&world).await;
    let body = api.send("POST", &url("/routes"), &key, Some(link(json!({})))).await.refused(402, "UPGRADE_REQUIRED");
    assert_eq!(body["entitlement"], json!({ "key": "routes", "value": 500, "usage": 500 }));
    assert!(unchanged(&world));
}

#[tokio::test]
async fn editing_changes_only_what_is_sent() {
    let world = World::default();
    let (api, key, _server) = setup(&world).await;
    let link = url(&format!("/routes/{}", world.my_link.id));
    let edit = |body: Value| {
        let (api, key, link) = (&api, &key, &link);
        async move { api.send("PATCH", link, key, Some(body)).await }
    };
    let rules = json!([{ "destination": "https://me.test/de", "countries": ["DE"] }]);
    edit(json!({ "rules": rules })).await.expect(200);
    let changed = edit(json!({ "destination": "https://me.test/new" })).await.expect(200);
    assert_eq!(changed["destination"], "https://me.test/new");
    assert_eq!((&changed["tags"], &changed["rules"]), (&json!(["campaign"]), &rules));
    assert_eq!(edit(json!({ "rules": [] })).await.expect(200)["rules"], json!([]));

    for field in ["path", "domain", "status", "workspace_id"] {
        let body = edit(json!({ field: "x" })).await.refused(400, "VALIDATION_ERROR");
        assert!(body["message"].as_str().unwrap().contains(field), "{body}");
    }
    edit(json!({})).await.refused(400, "VALIDATION_ERROR");
    assert_eq!(api.get(&link, &key).await.expect(200)["path"], "spring");
}

#[tokio::test]
async fn routing_that_rules_cannot_express_is_marked_and_kept() {
    let odd = serde_json::from_value(json!({ "os": { "eq": "iOS" }, "month": { "eq": 12 } })).unwrap();
    let condition = crate::domain::entities::ConditionalRouting { key: "x".into(), condition: odd, dest: Some("https://me.test/x".into()) };
    for policy in [RoutingPolicy::Mirroring, RoutingPolicy::Conditional { conditions: vec![condition] }] {
        let mut world = World::default();
        world.my_link.policy = policy.clone();
        let (api, key, _server) = setup(&world).await;
        let link = url(&format!("/routes/{}", world.my_link.id));
        let body = api.get(&link, &key).await.expect(200);
        assert_eq!((&body["rules"], &body["routing"]), (&json!([]), &json!("other")));
        api.send("PATCH", &link, &key, Some(json!({ "rules": [] }))).await.refused(400, "VALIDATION_ERROR");
        assert!(unchanged(&world));
        api.send("PATCH", &link, &key, Some(json!({ "tags": ["x"] }))).await.expect(200);
        assert_eq!(world.saved.lock().unwrap()[&world.my_link.id].policy, policy);
    }
}

#[tokio::test]
async fn deleting_removes_the_link_everywhere() {
    let world = World::default();
    let (api, key, server) = setup(&world).await;
    let link = url(&format!("/routes/{}", world.my_link.id));
    assert_eq!(api.send("DELETE", &link, &key, None).await.expect(204), Value::Null);
    let removed = server.received_requests().await.unwrap().iter().any(|r| r.method.as_str() == "DELETE");
    assert!(removed, "removed from the click-router");
    api.get(&link, &key).await.refused(404, "NOT_FOUND");
    assert_eq!(ids(&api.get(&url("/routes"), &key).await.expect(200)).len(), 0);
}

#[tokio::test]
async fn a_workspace_suspended_by_plan_can_be_read_but_not_changed() {
    let mut world = World::default();
    world.personal.suspended_by_plan = true;
    let (api, key, _server) = setup(&world).await;
    let link = url(&format!("/routes/{}", world.my_link.id));
    api.send("PATCH", &link, &key, Some(json!({ "tags": [] }))).await.refused(402, "UPGRADE_REQUIRED");
    api.send("DELETE", &link, &key, None).await.refused(402, "UPGRADE_REQUIRED");
    assert!(unchanged(&world));
    api.get(&link, &key).await.expect(200);
}

// Bulk ----------------------------------------------------------------------

fn entry(path: &str) -> Value {
    json!({ "destination": "https://me.test/x", "domain": "go.me.test", "path": path })
}

#[tokio::test]
async fn a_batch_is_created_with_generated_paths() {
    let world = World::default();
    let (api, key, _server) = setup(&world).await;
    let mut links: Vec<Value> = (0..99).map(|i| entry(&format!("b{i}"))).collect();
    links.push(json!({ "destination": "https://me.test/x", "domain": "go.me.test" }));
    let body = api.send("POST", &url("/routes/bulk"), &key, Some(json!({ "routes": links }))).await.expect(201);
    let created = body["data"].as_array().unwrap();
    assert_eq!((created.len(), &created[1]["path"]), (100, &json!("b1")));
    assert!(!created[99]["path"].as_str().unwrap().is_empty());
}

#[tokio::test]
async fn a_batch_with_failing_links_creates_none_and_names_each() {
    let mut world = World::default();
    let mut second = world.my_link.clone();
    (second.id, second.link) = (Uuid::new_v4(), "autumn".into());
    world.team_link = second;
    let (api, key, _server) = setup(&world).await;
    let bulk = |links: Vec<Value>| {
        let (api, key) = (&api, &key);
        async move { api.send("POST", &url("/routes/bulk"), key, Some(json!({ "routes": links }))).await }
    };
    let positions = |body: &Value| body["entries"].as_array().unwrap().iter().map(|e| e["index"].as_u64().unwrap()).collect::<Vec<_>>();

    let mut links: Vec<Value> = (0..50).map(|i| entry(&format!("b{i}"))).collect();
    (links[7], links[31]) = (entry("spring"), entry("autumn"));
    let body = bulk(links).await.refused(400, "VALIDATION_ERROR");
    assert_eq!(positions(&body), [7, 31]);
    assert_eq!(body["entries"][0]["code"], "CONFLICT");

    let mut with_rules = entry("r");
    with_rules["rules"] = json!([]);
    let body = bulk(vec![entry("ok"), with_rules, json!({ "destination": 5 })]).await.refused(400, "VALIDATION_ERROR");
    assert_eq!(positions(&body), [1, 2]);
    assert!(body["entries"][0]["message"].as_str().unwrap().contains("`rules`"));

    let body = bulk(vec![entry("same"), entry("same"), entry(".well-known/shortas/x")]).await.refused(400, "VALIDATION_ERROR");
    assert_eq!(positions(&body), [1, 2]);

    let body = bulk((0..101).map(|i| entry(&format!("b{i}"))).collect()).await.refused(400, "VALIDATION_ERROR");
    assert!(body["message"].as_str().unwrap().contains("101"), "{body}");
    bulk(vec![]).await.refused(400, "VALIDATION_ERROR");
    assert!(unchanged(&world));
}

#[tokio::test]
async fn a_batch_that_reaches_the_limit_halfway_creates_none() {
    let mut world = World::default();
    world.plans.routes_used = 498;
    let (api, key, _server) = setup(&world).await;
    let links: Vec<Value> = (0..5).map(|i| entry(&format!("b{i}"))).collect();
    let body = api.send("POST", &url("/routes/bulk"), &key, Some(json!({ "routes": links }))).await.refused(402, "UPGRADE_REQUIRED");
    assert_eq!(body["entitlement"]["key"], "routes");
    assert!(unchanged(&world));
}

// Statistics ----------------------------------------------------------------

/// The click store's figures for one scope.
async fn figures(server: &MockServer, scope: (&'static str, String), without: &'static str) {
    let get = |name: &str| {
        Mock::given(method("GET")).and(path(format!("/v1/stats/{name}"))).and(query_param(scope.0, scope.1.clone())).and(query_param_is_missing(without))
    };
    let day = |date: &str, n: i64| json!({ "date": date, "total_clicks": n, "unique_clicks": n / 2, "bot_clicks": 1, "human_clicks": n - 1, "unique_ips": 1 });
    let answers = [
        ("summary", json!({ "total_clicks": 40, "unique_clicks": 19, "bot_clicks": 2, "human_clicks": 38, "visitors": 15 })),
        ("daily", json!([day("2026-12-01", 10), day("2026-12-04", 30)])),
        ("geographic", json!([
            { "continent": "EU", "country": "DE", "location": "Berlin", "total_clicks": 20, "unique_clicks": 9, "unique_ips": 9 },
            { "continent": "EU", "country": "FR", "location": null, "total_clicks": 12, "unique_clicks": 5, "unique_ips": 5 },
            { "continent": "EU", "country": "DE", "location": "Bonn", "total_clicks": 8, "unique_clicks": 5, "unique_ips": 5 },
        ])),
        ("devices", json!([{ "device_family": "iPhone", "os_family": "iOS", "total_clicks": 40, "unique_clicks": 19 }])),
        ("browsers", json!([{ "user_agent_family": "Safari", "user_agent_version": "17", "total_clicks": 40, "unique_clicks": 19 }])),
        ("sources", json!({ "sources": [
            { "source": "_direct", "total_clicks": 30, "unique_clicks": 15, "unique_ips": 1 },
            { "source": "app:instagram", "total_clicks": 10, "unique_clicks": 4, "unique_ips": 1 },
        ], "recorded_clicks": 40, "not_recorded": 0, "recorded_since": null })),
    ];
    for (name, body) in answers {
        get(name).respond_with(ResponseTemplate::new(200).set_body_json(body)).mount(server).await;
    }
}

#[tokio::test]
async fn a_links_statistics_equal_the_dashboards_and_fill_empty_days() {
    let world = World::default();
    let (api, key, server) = setup(&world).await;
    let link = world.my_link.id;
    figures(&server, ("route_id", link.to_string()), "workspace_id").await;
    let period = format!("route_id={link}&from=2026-12-01&to=2026-12-07");
    let stats = api.get(&url(&format!("/stats/summary?{period}")), &key).await.expect(200);
    let shown = api.get(&format!("/api/v1/workspaces/{}/stats/summary?route_id={link}&from=2026-12-01&to=2026-12-07", world.personal.id), &as_user(ME)).await.expect(200);
    for figure in ["total_clicks", "unique_clicks", "bot_clicks"] {
        assert_eq!(stats[figure], shown[figure], "{figure}");
    }
    let daily = stats["daily"].as_array().unwrap();
    assert_eq!(daily.len(), 7);
    assert_eq!(daily[0], json!({ "date": "2026-12-01", "total_clicks": 10, "unique_clicks": 5, "bot_clicks": 1 }));
    assert_eq!(daily[1], json!({ "date": "2026-12-02", "total_clicks": 0, "unique_clicks": 0, "bot_clicks": 0 }));

    let countries = api.get(&url(&format!("/stats/geographic?{period}")), &key).await.expect(200);
    assert_eq!(countries["data"], json!([{ "name": "DE", "clicks": 28 }, { "name": "FR", "clicks": 12 }]));
    let first = api.get(&url(&format!("/stats/geographic?{period}&limit=1")), &key).await.expect(200);
    assert_eq!(first["data"].as_array().unwrap().len(), 1);
    let sources = api.get(&url(&format!("/stats/sources?{period}")), &key).await.expect(200);
    assert_eq!(sources["data"], json!([{ "name": "direct", "clicks": 30 }, { "name": "instagram", "clicks": 10 }]));
}

#[tokio::test]
async fn without_a_link_statistics_cover_the_keys_workspace() {
    let world = World::default();
    let (api, key, server) = setup(&world).await;
    figures(&server, ("workspace_id", world.personal.id.to_string()), "route_id").await;
    let performance = json!([{ "route_id": world.my_link.id, "route_name": null, "route_domain_name": null, "total_clicks": 40,
        "unique_visitors": 15, "bot_clicks": 2, "human_clicks": 38, "countries_reached": 2, "device_types": 1 }]);
    Mock::given(path("/v1/stats/route-performance")).and(query_param("workspace_id", world.personal.id.to_string()))
        .respond_with(ResponseTemplate::new(200).set_body_json(performance)).mount(&server).await;

    let stats = api.get(&url("/stats/summary"), &key).await.expect(200);
    assert_eq!((&stats["total_clicks"], stats["daily"].as_array().unwrap().len()), (&json!(40), 30));
    assert_eq!(stats["to"], Utc::now().date_naive().to_string());
    for (kind, name) in [("devices", "iPhone"), ("browsers", "Safari")] {
        assert_eq!(api.get(&url(&format!("/stats/{kind}")), &key).await.expect(200)["data"], json!([{ "name": name, "clicks": 40 }]));
    }
    let links = api.get(&url("/stats/route-performance"), &key).await.expect(200);
    assert_eq!(links["data"], json!([{ "id": world.my_link.id, "short_url": "https://go.me.test/spring", "clicks": 40 }]));

    api.get(&url("/stats/visitors"), &key).await.refused(404, "NOT_FOUND");
    for bad in ["from=2025-01-01&to=2026-12-01", "from=2026-12-02&to=2026-12-01", "from=yesterday"] {
        api.get(&url(&format!("/stats/summary?{bad}")), &key).await.refused(400, "VALIDATION_ERROR");
    }
}

#[tokio::test]
async fn over_the_click_limit_statistics_are_upgrade_required() {
    let mut world = World::default();
    world.plans.clicks_used = 12_000;
    world.conversions = vec![conversion_in(world.personal.id)];
    let conversion = world.conversions[0].id;
    let (api, key, _server) = setup(&world).await;
    for path in ["/stats/summary".to_string(), "/stats/geographic".into(), format!("/conversions/{conversion}/stats/summary")] {
        let body = api.get(&url(&path), &key).await.refused(402, "UPGRADE_REQUIRED");
        assert_eq!(body["entitlement"]["key"], "monthly_clicks", "{path}");
    }
}

#[tokio::test]
async fn our_own_failures_are_not_explained() {
    let world = World::default();
    let (api, key, _server) = setup(&world).await;
    // Nothing answers for the click store here.
    let body = api.get(&url("/stats/summary"), &key).await.refused(502, "EXTERNAL_SERVICE_ERROR");
    assert_eq!(body["message"], "Shortas could not complete this request. Try again later.");
}

// Conversions ---------------------------------------------------------------

#[tokio::test]
async fn conversions_are_read_without_their_secret() {
    let mut world = World::default();
    let (mine, secret) = Conversion::new(world.personal.id, definition(), ME.into());
    world.conversions = vec![mine.clone(), conversion_in(world.team.id)];
    let (api, key, server) = setup(&world).await;
    let summary = |conversions: u64, net: &str| json!({
        "conversions": conversions, "clicks": 200, "converting_clicks": 8, "rate": 0.04, "unattributed": 1,
        "currencies": [{ "currency": "EUR", "conversions": conversions, "net_revenue": net, "average_value": "12.5", "revenue_per_click": "0.5" }],
    });
    Mock::given(path_regex("conversion.*summary")).respond_with(ResponseTemplate::new(200).set_body_json(
        json!({ "current": summary(8, "100"), "previous": summary(2, "20"), "incomplete_from": "2026-03-20" }),
    )).mount(&server).await;

    let list = api.get(&url("/conversions"), &key).await.expect(200);
    assert_eq!(ids(&list), [mine.id.to_string()]);
    let one = api.get(&url(&format!("/conversions/{}", mine.id)), &key).await.expect(200);
    assert_eq!(one, list["data"][0]);
    assert_eq!(one["status"], "draft");

    let path = format!("/conversions/{}/stats/summary?from=2026-03-01&to=2026-03-31", mine.id);
    let stats = api.get(&url(&path), &key).await.expect(200);
    assert_eq!(
        stats,
        json!({
            "from": "2026-03-01", "to": "2026-03-31", "conversions": 8, "clicks": 200, "converting_clicks": 8,
            "conversion_rate": 0.04,
            "revenue": [{ "currency": "EUR", "conversions": 8, "net_revenue": "100", "average_value": "12.5" }],
        })
    );
    let dashboard = format!("/api/v1/workspaces/{}/conversions/{}/stats/summary?from=2026-03-01&to=2026-03-31", world.personal.id, mine.id);
    let shown = api.get(&dashboard, &as_user(ME)).await.expect(200);
    assert_eq!(stats["conversion_rate"], shown["current"]["rate"]);
    assert_eq!(stats["revenue"][0]["net_revenue"], shown["current"]["currencies"][0]["net_revenue"]);

    for body in [&list, &one, &stats] {
        let text = body.to_string();
        assert!(!text.contains(&secret) && !text.contains(&mine.secret_hash) && !text.contains("secret"), "{text}");
    }
}

#[tokio::test]
async fn conversions_need_the_owners_entitlement() {
    let mut world = World::default();
    world.conversions = vec![conversion_in(world.personal.id)];
    world.plans.conversions = false;
    let id = world.conversions[0].id;
    let (api, key, _server) = setup(&world).await;
    for path in ["/conversions".to_string(), format!("/conversions/{id}"), format!("/conversions/{id}/stats/summary")] {
        let body = api.get(&url(&path), &key).await.refused(402, "UPGRADE_REQUIRED");
        assert_eq!(body["entitlement"]["key"], "conversions", "{path}");
    }
}

// Allowance -----------------------------------------------------------------

#[tokio::test]
async fn keys_of_a_person_share_an_allowance_apart_from_the_dashboard() {
    let world = World::default();
    let server = server().await;
    // Two at once, then one a second.
    let small = || RateLimiter::with_config(RateLimitConfig { max_requests: 60, window_seconds: 60, burst: 2 });
    let (api, _) = world.api_with(&server, small(), small()).await;
    let (first, second) = (world.key(ME, &world.personal, true).1, world.key(ME, &world.team, false).1);
    let colleague = world.key("boss", &world.team, true).1;
    api.get(&url("/domains"), &first).await.expect(200);
    api.get(&url("/domains"), &second).await.expect(200);
    let refused = api.get(&url("/domains"), &first).await;
    let wait: u64 = refused.headers["retry-after"].to_str().unwrap().parse().unwrap();
    refused.refused(429, "RATE_LIMIT_EXCEEDED");
    api.get(&url("/domains"), &second).await.refused(429, "RATE_LIMIT_EXCEEDED");

    api.get(&dashboard_routes(&world), &as_user(ME)).await.expect(200);
    api.get(&url("/domains"), &colleague).await.expect(200);

    assert_eq!(wait, 1);
    tokio::time::sleep(std::time::Duration::from_secs(wait)).await;
    api.get(&url("/domains"), &first).await.expect(200);
}

#[tokio::test]
async fn retry_after_is_the_real_wait_for_the_dashboard_too() {
    let world = World::default();
    let server = server().await;
    // One request every 7.5 seconds.
    let slow = RateLimiter::with_config(RateLimitConfig { max_requests: 8, window_seconds: 60, burst: 1 });
    let (api, _) = world.api_with(&server, slow, RateLimiter::new()).await;
    api.get(&dashboard_routes(&world), &as_user(ME)).await.expect(200);
    let refused = api.get(&dashboard_routes(&world), &as_user(ME)).await;
    assert_eq!((refused.status, refused.headers["retry-after"].to_str().unwrap()), (429, "8"));
}
