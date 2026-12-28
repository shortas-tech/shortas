//! Requests for routes, clicks and statistics under `workspaces/{workspace_id}`:
//! who gets through, and which routes are found there.

use serde_json::{json, Value};
use uuid::Uuid;
use wiremock::matchers::any;
use wiremock::{Mock, MockServer, ResponseTemplate};

use crate::domain::entities::Workspace;
use crate::presentation::mcp::test_world::{as_user, World, ME};

/// The click router, the click store and the search, which find nothing.
async fn server() -> MockServer {
    let server = MockServer::start().await;
    let nothing = json!({ "hits": { "total": { "value": 0 }, "hits": [] } });
    Mock::given(any()).respond_with(ResponseTemplate::new(200).set_body_json(nothing)).mount(&server).await;
    server
}

fn new_route(world: &World) -> Value {
    json!({ "switch": "main", "link": "new", "dest": "https://me.test/new", "domain_id": world.boss_domain.id })
}

/// Requests that name no route, with whether they need Owner or Admin.
fn of_workspace(world: &World) -> Vec<(&'static str, String, Option<Value>, bool)> {
    vec![
        ("GET", "routes".into(), None, false),
        ("GET", "routes/search?q=launch".into(), None, false),
        ("GET", format!("routes/suggest-link?domain_id={}", world.boss_domain.id), None, false),
        ("GET", "clickstream".into(), None, false),
        ("GET", "stats/summary".into(), None, false),
        ("GET", "stats/top-routes".into(), None, false),
        ("POST", "routes".into(), Some(new_route(world)), true),
        ("POST", "routes/bulk".into(), Some(json!({ "routes": [new_route(world)] })), true),
    ]
}

/// Requests for the route `id`, with whether they need Owner or Admin.
fn of_route(id: Uuid) -> Vec<(&'static str, String, Option<Value>, bool)> {
    vec![
        ("GET", format!("routes/{id}"), None, false),
        ("GET", format!("routes/{id}/qr/settings"), None, false),
        ("GET", format!("clickstream?route_id={id}"), None, false),
        ("GET", format!("stats/summary?route_id={id}"), None, false),
        ("GET", format!("stats/top-routes?route_ids={id}"), None, false),
        ("PUT", format!("routes/{id}"), Some(json!({ "dest": "https://me.test/changed" })), true),
        ("PUT", format!("routes/{id}/qr/settings"), Some(json!({})), true),
        ("POST", format!("routes/{id}/move"), Some(json!({ "workspace_id": Uuid::new_v4() })), true),
        ("DELETE", "routes/bulk".into(), Some(json!({ "ids": [id] })), true),
        ("DELETE", format!("routes/{id}"), None, true),
    ]
}

fn unchanged(world: &World) -> bool {
    world.saved.lock().unwrap().is_empty() && world.deleted.lock().unwrap().is_empty()
}

#[tokio::test]
async fn only_members_get_through() {
    let world = World::default();
    let api = world.api(&server().await).await;
    let requests = of_workspace(&world).into_iter().chain(of_route(world.team_link.id));
    for (method, path, body, _) in requests {
        let url = format!("/api/v1/workspaces/{}/{path}", world.team.id);
        api.send(method, &url, &as_user("stranger"), body.clone()).await.refused(403, "FORBIDDEN");
        let url = format!("/api/v1/workspaces/{}/{path}", Uuid::new_v4());
        api.send(method, &url, &as_user(ME), body.clone()).await.refused(403, "FORBIDDEN");
        let url = format!("/api/v1/workspaces/nope/{path}");
        let answer = api.send(method, &url, &as_user(ME), body).await.refused(400, "VALIDATION_ERROR");
        assert!(answer["message"].as_str().unwrap().contains("workspace ID"), "{answer}");
    }
    assert!(unchanged(&world));
}

#[tokio::test]
async fn every_member_reads_and_only_owner_and_admins_write() {
    for role in ["Member", "Admin", "Owner"] {
        let world = World::default();
        // The Owner is somebody else than the Member and the Admin.
        let user = if role == "Owner" { "boss" } else { ME };
        *world.team_role.lock().unwrap() = Some(if role == "Admin" { "Admin" } else { "Member" });
        let api = world.api(&server().await).await;
        for (method, path, body, writes) in of_workspace(&world).into_iter().chain(of_route(world.team_link.id)) {
            // What the click store and the file store answer isn't the point.
            let answer = api.send(method, &format!("/api/v1/workspaces/{}/{path}", world.team.id), &as_user(user), body).await;
            let forbidden = (answer.status, answer.body["code"].as_str()) == (403, Some("FORBIDDEN"));
            // Everyone is refused the made-up workspace to move to.
            assert_eq!(forbidden, (writes && role == "Member") || path.ends_with("/move"), "{role} {method} {path}: {answer:?}");
            assert_ne!(answer.status, 404, "{role} {method} {path}: {answer:?}");
            world.deleted.lock().unwrap().clear();
        }
        assert_eq!(unchanged(&world), role == "Member");
    }
}

/// The caller is an Admin in both workspaces.
#[tokio::test]
async fn a_route_of_another_workspace_is_not_found() {
    let world = World::default();
    *world.team_role.lock().unwrap() = Some("Admin");
    let api = world.api(&server().await).await;
    for (method, path, body, _) in of_route(world.team_link.id) {
        let url = format!("/api/v1/workspaces/{}/{path}", world.personal.id);
        api.send(method, &url, &as_user(ME), body).await.refused(404, "NOT_FOUND");
    }
    let swap = format!("/api/v1/workspaces/{}/routes/{}/swap", world.personal.id, world.team_link.id);
    api.send("POST", &swap, &as_user(ME), Some(json!({ "with": world.my_link.id }))).await.refused(404, "NOT_FOUND");
    let both = json!({ "ids": [world.my_link.id, world.team_link.id] });
    let url = format!("/api/v1/workspaces/{}/routes/bulk", world.personal.id);
    api.send("DELETE", &url, &as_user(ME), Some(both)).await.refused(404, "NOT_FOUND");
    assert!(unchanged(&world), "not even the one that is there");
}

#[tokio::test]
async fn a_list_has_the_routes_of_its_workspace_whoever_created_them() {
    let world = World::default();
    let api = world.api(&server().await).await;
    for (workspace, link) in [(world.personal.id, &world.my_link), (world.team.id, &world.team_link)] {
        let list = api.get(&format!("/api/v1/workspaces/{workspace}/routes"), &as_user(ME)).await.expect(200);
        let ids: Vec<&str> = list["data"].as_array().unwrap().iter().map(|r| r["id"].as_str().unwrap()).collect();
        assert_eq!(ids, [link.id.to_string()]);
        assert_eq!(list["data"][0]["properties"]["workspace_id"], json!(workspace));
    }
}

#[tokio::test]
async fn a_new_route_belongs_to_the_workspace_and_its_owner() {
    let world = World::default();
    *world.team_role.lock().unwrap() = Some("Admin");
    let api = world.api(&server().await).await;
    let url = format!("/api/v1/workspaces/{}/routes", world.team.id);

    let mut named = new_route(&world);
    named["properties"] = json!({ "workspace_id": world.team.id });
    let refused = api.send("POST", &url, &as_user(ME), Some(named)).await.refused(400, "VALIDATION_ERROR");
    assert!(refused["message"].as_str().unwrap().contains("workspace_id"), "{refused}");
    assert!(unchanged(&world));

    api.send("POST", &url, &as_user(ME), Some(new_route(&world))).await.expect(201);
    let saved = world.saved.lock().unwrap().values().next().unwrap().clone();
    assert_eq!(saved.properties.workspace_id, world.team.id);
    assert_eq!((saved.properties.owner_id.as_deref(), saved.properties.creator_id.as_deref()), (Some("boss"), Some(ME)));
}

#[tokio::test]
async fn a_route_moves_to_another_workspace_of_its_owner() {
    let second = Workspace::new("Marketing".into(), "User".into());
    let world = World { second: Some(second.clone()), ..World::default() };
    let api = world.api(&server().await).await;
    let id = world.my_link.id;
    let url = format!("/api/v1/workspaces/{}/routes/{id}", world.personal.id);

    // An Admin in the target isn't enough: its Owner is somebody else.
    *world.team_role.lock().unwrap() = Some("Admin");
    let body = Some(json!({ "workspace_id": world.team.id }));
    let refused = api.send("POST", &format!("{url}/move"), &as_user(ME), body).await.refused(400, "VALIDATION_ERROR");
    assert!(refused["message"].as_str().unwrap().contains("both workspaces need the same Owner"), "{refused}");
    assert!(unchanged(&world));

    let moved = api.send("POST", &format!("{url}/move"), &as_user(ME), Some(json!({ "workspace_id": second.id }))).await.expect(200);
    assert_eq!((&moved["link"], &moved["properties"]["workspace_id"]), (&json!("spring"), &json!(second.id)));
    api.get(&url, &as_user(ME)).await.refused(404, "NOT_FOUND");
    api.get(&format!("/api/v1/workspaces/{}/routes/{id}", second.id), &as_user(ME)).await.expect(200);
}

#[tokio::test]
async fn browsers_can_ask_before_signing_in() {
    let world = World::default();
    let api = world.api(&server().await).await;
    let answer = api.send("OPTIONS", &format!("/api/v1/workspaces/{}/routes", world.team.id), &as_user("stranger"), None).await;
    assert!(answer.status < 300, "{answer:?}");
}

#[tokio::test]
async fn former_paths_are_gone() {
    let world = World::default();
    let api = world.api(&server().await).await;
    let id = world.my_link.id;
    let flat = of_workspace(&world).into_iter().chain(of_route(id)).map(|(method, path, body, _)| (method, format!("/api/v1/{path}"), body));
    let reindex = ("POST", format!("/api/v1/workspaces/{}/routes/search/reindex", world.personal.id), None);
    let swap = ("POST", format!("/api/v1/routes/{id}/swap"), Some(json!({ "with": id })));
    for (method, url, body) in flat.chain([reindex, swap]) {
        let answer = api.send(method, &url, &as_user(ME), body).await;
        assert_eq!((answer.status, &answer.body["data"]), (404, &Value::Null), "{method} {url}");
    }
    let bulk = format!("/api/v1/workspaces/{}/routes/bulk", world.personal.id);
    let answer = api.send("PUT", &bulk, &as_user(ME), Some(json!({ "routes": [] }))).await;
    assert!(matches!(answer.status, 400 | 404 | 405), "{answer:?}");
    assert!(unchanged(&world));
}
