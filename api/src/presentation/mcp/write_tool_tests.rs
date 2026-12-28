//! Write tools over `tools/call`, against [`World`].

use serde_json::{json, Value};
use wiremock::matchers::{method, path_regex};
use wiremock::{Mock, MockServer, ResponseTemplate};

use super::test_world::{World, DASHBOARD, ME};
use crate::domain::entities::{BlockedReason, ConditionalRouting, RouteStatus, RoutingPolicy};

/// A wiremock server whose click-router accepts every route.
async fn server() -> MockServer {
    let server = MockServer::start().await;
    Mock::given(method("PUT")).and(path_regex("^/v1/routes/.+$")).respond_with(ResponseTemplate::new(200)).mount(&server).await;
    server
}

async fn router_puts(server: &MockServer) -> usize {
    server.received_requests().await.unwrap().iter().filter(|r| r.method.as_str() == "PUT").count()
}

// 6.1 -----------------------------------------------------------------------

#[tokio::test]
async fn create_link_in_the_personal_workspace_returns_the_short_url() {
    let world = World::default();
    let server = server().await;
    let body = world
        .service(&server).await
        .call("create_link", json!({ "destination": "https://me.test/new", "domain_id": world.my_domain.id, "tags": ["q4"] }))
        .await
        .ok();

    let path = body["path"].as_str().unwrap();
    assert!(!path.is_empty(), "path generated: {body}");
    assert_eq!(body["short_url"], format!("https://go.me.test/{path}"));
    assert_eq!(body["workspace_id"], world.personal.id.to_string());
    assert_eq!(body["tags"], json!(["q4"]));

    let saved = world.saved.lock().unwrap();
    let route = saved.values().next().expect("saved");
    assert_eq!(route.properties.owner_id.as_deref(), Some(ME));
    assert_eq!(route.dest.as_deref(), Some("https://me.test/new"));
    drop(saved);
    assert_eq!(router_puts(&server).await, 1, "sent to the click-router");
}

#[tokio::test]
async fn create_link_with_a_custom_path_on_a_shared_domain() {
    let world = World::default();
    let server = server().await;
    let body = world
        .service(&server).await
        .call("create_link", json!({ "destination": "https://me.test/x", "domain_id": world.shared_domain.id, "path": "/Black-Friday" }))
        .await
        .ok();
    assert_eq!(body["short_url"], "https://shortas.space/black-friday");
}

#[tokio::test]
async fn create_link_that_is_taken_is_a_conflict() {
    let world = World::default();
    let server = server().await;
    let body = world
        .service(&server).await
        .call("create_link", json!({ "destination": "https://me.test/x", "domain_id": world.my_domain.id, "path": "spring" }))
        .await
        .err();
    assert_eq!(body["code"], "CONFLICT");
    assert!(body["message"].as_str().unwrap().contains("already exists"), "{body}");
    assert!(world.saved.lock().unwrap().is_empty());
}

#[tokio::test]
async fn create_link_at_the_route_limit_is_upgrade_required() {
    let mut world = World::default();
    world.plans.routes_used = 500;
    let server = server().await;
    let body = world
        .service(&server).await
        .call("create_link", json!({ "destination": "https://me.test/x", "domain_id": world.my_domain.id }))
        .await
        .err();
    assert_eq!(body["code"], "UPGRADE_REQUIRED");
    assert_eq!(body["entitlement"], json!({ "key": "routes", "value": 500, "usage": 500 }));
    assert!(world.saved.lock().unwrap().is_empty());
}

#[tokio::test]
async fn create_link_in_a_suspended_workspace_is_refused() {
    let mut world = World::default();
    world.personal.suspended_by_plan = true;
    let server = server().await;
    let called = world
        .service(&server).await
        .call("create_link", json!({ "destination": "https://me.test/x", "domain_id": world.my_domain.id }))
        .await;
    assert!(called.is_error, "{:?}", called.body);
    assert!(world.saved.lock().unwrap().is_empty());
    assert_eq!(router_puts(&server).await, 0);
}

#[tokio::test]
async fn create_link_without_a_personal_workspace_points_to_the_dashboard() {
    let world = World { set_up: false, ..Default::default() };
    let server = server().await;
    let body = world
        .service(&server).await
        .call("create_link", json!({ "destination": "https://me.test/x", "domain_id": world.my_domain.id }))
        .await
        .err();
    assert!(body["message"].as_str().unwrap().contains("Open the Shortas dashboard"), "{body}");
    assert!(world.saved.lock().unwrap().is_empty());
}

#[tokio::test]
async fn create_link_checks_its_input_and_access() {
    let world = World::default();
    let server = server().await;
    let mcp = world.service(&server).await;
    let bad_url = mcp.call("create_link", json!({ "destination": "javascript:alert(1)", "domain_id": world.my_domain.id })).await;
    assert_eq!(bad_url.code(), "VALIDATION_ERROR");
    let foreign = mcp.call("create_link", json!({ "destination": "https://me.test/x", "domain_id": world.stranger_domain.id })).await;
    assert_eq!(foreign.code(), "NOT_FOUND");
    let as_member = mcp
        .call("create_link", json!({ "destination": "https://me.test/x", "domain_id": world.boss_domain.id, "workspace_id": world.team.id }))
        .await;
    assert_eq!(as_member.code(), "FORBIDDEN", "plain members cannot create links");
    assert!(world.saved.lock().unwrap().is_empty());
}

// 6.2 -----------------------------------------------------------------------

fn batch(world: &World, n: usize) -> Vec<Value> {
    (0..n)
        .map(|i| {
            let mut entry = json!({ "destination": format!("https://me.test/{i}"), "domain_id": world.my_domain.id });
            if i % 2 == 0 {
                entry["path"] = json!(format!("p{i:02}"));
            }
            entry
        })
        .collect()
}

#[tokio::test]
async fn bulk_create_20_in_input_order() {
    let world = World::default();
    let server = server().await;
    let body = world.service(&server).await.call("bulk_create_links", json!({ "links": batch(&world, 20) })).await.ok();
    assert_eq!(body["created"], 20, "{body}");
    let links = body["links"].as_array().unwrap();
    for (i, link) in links.iter().enumerate() {
        assert_eq!(link["destination"], format!("https://me.test/{i}"));
        if i % 2 == 0 {
            assert_eq!(link["path"], format!("p{i:02}"));
        }
        assert!(link["short_url"].as_str().unwrap().starts_with("https://go.me.test/"));
    }
    let paths: std::collections::HashSet<_> = links.iter().map(|l| l["path"].as_str().unwrap()).collect();
    assert_eq!(paths.len(), 20, "unique paths");
    assert_eq!(world.saved.lock().unwrap().len(), 20);
}

#[tokio::test]
async fn bulk_create_over_100_creates_nothing() {
    let world = World::default();
    let server = server().await;
    let body = world.service(&server).await.call("bulk_create_links", json!({ "links": batch(&world, 101) })).await.err();
    assert_eq!(body["code"], "VALIDATION_ERROR");
    assert!(body["message"].as_str().unwrap().contains("At most 100"), "{body}");
    assert!(world.saved.lock().unwrap().is_empty());
}

#[tokio::test]
async fn bulk_create_with_a_conflicting_entry_creates_nothing() {
    let world = World::default();
    let server = server().await;
    let mut links = batch(&world, 10);
    links[7]["path"] = json!("spring");
    links[3]["path"] = json!("p00");
    links[5]["destination"] = json!("not a url");
    let body = world.service(&server).await.call("bulk_create_links", json!({ "links": links })).await.err();
    let entries: Vec<(u64, &str)> = body["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| (e["index"].as_u64().unwrap(), e["code"].as_str().unwrap()))
        .collect();
    assert_eq!(entries, vec![(3, "CONFLICT"), (5, "VALIDATION_ERROR"), (7, "CONFLICT")], "{body}");
    assert!(world.saved.lock().unwrap().is_empty());
    assert_eq!(router_puts(&server).await, 0);
}

#[tokio::test]
async fn bulk_create_past_the_route_limit_creates_nothing() {
    let mut world = World::default();
    world.plans.routes_used = 490;
    let server = server().await;
    let body = world.service(&server).await.call("bulk_create_links", json!({ "links": batch(&world, 20) })).await.err();
    assert_eq!(body["code"], "UPGRADE_REQUIRED");
    assert_eq!(body["entitlement"]["key"], "routes");
    assert!(world.saved.lock().unwrap().is_empty());
}

// 6.3 -----------------------------------------------------------------------

#[tokio::test]
async fn update_link_changes_only_the_destination() {
    let world = World::default();
    let server = server().await;
    let body = world
        .service(&server).await
        .call("update_link", json!({ "link_id": world.my_link.id, "destination": "https://me.test/summer" }))
        .await
        .ok();
    assert_eq!(body["destination"], "https://me.test/summer");
    assert_eq!(body["path"], "spring");
    assert_eq!(body["tags"], json!(["campaign"]));
    let saved = world.saved.lock().unwrap();
    assert_eq!(saved[&world.my_link.id].dest.as_deref(), Some("https://me.test/summer"));
}

#[tokio::test]
async fn update_link_keeps_a_blocked_link_blocked() {
    let mut world = World::default();
    world.my_link.status = RouteStatus::Blocked(BlockedReason::Reasoned("phishing".into()));
    let server = server().await;
    let body = world
        .service(&server).await
        .call("update_link", json!({ "link_id": world.my_link.id, "tags": ["fixed"] }))
        .await
        .ok();
    assert_eq!(body["status"], "blocked");
    assert_eq!(body["tags"], json!(["fixed"]));
    assert!(!world.saved.lock().unwrap()[&world.my_link.id].status.is_active());
}

#[tokio::test]
async fn update_link_refuses_links_i_cannot_change() {
    let world = World::default();
    let server = server().await;
    let mcp = world.service(&server).await;
    let stranger = mcp.call("update_link", json!({ "link_id": world.stranger_link.id, "destination": "https://x.test" })).await;
    assert_eq!(stranger.code(), "NOT_FOUND");
    let team = mcp.call("update_link", json!({ "link_id": world.team_link.id, "destination": "https://x.test" })).await;
    assert_eq!(team.code(), "FORBIDDEN", "plain members can read but not change");
    let nothing = mcp.call("update_link", json!({ "link_id": world.my_link.id })).await;
    assert_eq!(nothing.code(), "VALIDATION_ERROR");
    assert!(world.saved.lock().unwrap().is_empty());
}

#[tokio::test]
async fn update_link_in_a_suspended_workspace_is_refused() {
    let mut world = World::default();
    world.personal.suspended_by_plan = true;
    let server = server().await;
    let called = world
        .service(&server).await
        .call("update_link", json!({ "link_id": world.my_link.id, "destination": "https://me.test/summer" }))
        .await;
    assert!(called.is_error, "{:?}", called.body);
    assert!(world.saved.lock().unwrap().is_empty());
}

// 6.4 -----------------------------------------------------------------------

#[tokio::test]
async fn exactly_the_v1_tools_are_exposed() {
    let world = World::default();
    let server = server().await;
    let tools = world.service(&server).await.tools().await;
    let mut names: Vec<&str> = tools.iter().map(|t| t["name"].as_str().unwrap()).collect();
    names.sort();
    assert_eq!(
        names,
        vec![
            "bulk_create_links", "create_link", "get_conversion_summary", "get_link", "get_link_stats",
            "get_plan_usage", "get_qr_code", "get_workspace_top_links", "list_domains", "list_workspaces",
            "search_links", "update_link",
        ]
    );
    for name in names {
        for verb in ["delete", "remove", "invite", "member", "set_", "add_", "verify"] {
            assert!(!name.contains(verb), "{name} looks like a v1-excluded action");
        }
    }
}

// Plan: the `mcp` entitlement ------------------------------------------------

#[tokio::test]
async fn a_plan_without_mcp_refuses_every_tool_but_still_lists_them() {
    let mut world = World::default();
    world.plans.mcp = false;
    let server = server().await;
    let mcp = world.service(&server).await;

    let tools = mcp.tools().await;
    assert_eq!(tools.len(), 12, "clients can connect and see what Pro unlocks");
    let link = json!({ "link_id": world.my_link.id });
    let calls = [
        ("list_workspaces", json!({})),
        ("search_links", json!({})),
        ("get_link", link.clone()),
        ("get_plan_usage", json!({})),
        ("create_link", json!({ "destination": "https://me.test/x", "domain_id": world.my_domain.id })),
        ("bulk_create_links", json!({ "links": batch(&world, 2) })),
        ("update_link", json!({ "link_id": world.my_link.id, "destination": "https://me.test/y" })),
    ];
    for (tool, args) in calls {
        let body = mcp.call(tool, args).await.err();
        assert_eq!(body["code"], "UPGRADE_REQUIRED", "{tool}");
        assert_eq!(body["entitlement"]["key"], "mcp", "{tool}");
        assert_eq!(body["entitlement"]["value"], false, "{tool}");
        assert!(body["message"].as_str().unwrap().contains("Upgrade to Pro"), "{tool}: {body}");
    }
    assert!(world.saved.lock().unwrap().is_empty(), "nothing was changed");
    assert_eq!(router_puts(&server).await, 0);
}

#[tokio::test]
async fn plan_usage_shows_mcp_access() {
    let world = World::default();
    let server = server().await;
    let body = world.service(&server).await.call("get_plan_usage", json!({})).await.ok();
    assert_eq!(body["features"]["mcp"], true);
}

// Conditional rules -------------------------------------------------------------

fn app_store_rules() -> Value {
    json!([
        { "destination": "https://apps.apple.com/app/x", "operating_systems": ["iOS"] },
        { "destination": "https://play.google.com/store/apps/x", "operating_systems": ["Android"], "countries": ["us", "GB"] },
    ])
}

#[tokio::test]
async fn create_link_with_rules_routes_matching_clicks_and_sends_them_to_the_router() {
    let world = World::default();
    let server = server().await;
    let body = world
        .service(&server).await
        .call("create_link", json!({
            "destination": "https://me.test/app", "domain_id": world.my_domain.id, "rules": app_store_rules(),
        }))
        .await
        .ok();
    assert_eq!(body["destination"], "https://me.test/app");
    assert_eq!(body["rules"], json!([
        { "destination": "https://apps.apple.com/app/x", "operating_systems": ["iOS"] },
        { "destination": "https://play.google.com/store/apps/x", "countries": ["US", "GB"], "operating_systems": ["Android"] },
    ]));

    let policy = world.saved.lock().unwrap().values().next().expect("saved").policy.clone();
    let RoutingPolicy::Conditional { conditions } = &policy else { panic!("{policy:?}") };
    assert_eq!(conditions[1].key, "cond-1");
    assert_eq!(
        serde_json::to_value(&conditions[1].condition).unwrap(),
        json!({ "default_operator": "And", "country": { "in": ["US", "GB"] }, "os": { "in": ["Android"] } })
    );
    // The router gets the link once, rules with their destinations and in
    // snake_case: click-router-api builds one route per rule from it.
    let sent: Vec<Value> = server
        .received_requests().await.unwrap()
        .iter()
        .filter(|r| r.method.as_str() == "PUT")
        .map(|r| serde_json::from_slice(&r.body).unwrap())
        .collect();
    assert_eq!(sent.len(), 1, "{sent:?}");
    let rule = &sent[0]["policy"]["Conditional"][1];
    assert_eq!(rule["dest"], "https://play.google.com/store/apps/x");
    assert_eq!(rule["condition"]["default_operator"], "And", "{rule}");
    assert_eq!(rule["condition"]["country"], json!({ "in": ["US", "GB"] }));
}

#[tokio::test]
async fn create_link_with_a_bad_rule_creates_nothing() {
    let world = World::default();
    let server = server().await;
    let body = world
        .service(&server).await
        .call("create_link", json!({
            "destination": "https://me.test/app", "domain_id": world.my_domain.id,
            "rules": [{ "destination": "https://a.test", "percent": 30 }, { "destination": "https://b.test" }],
        }))
        .await
        .err();
    assert_eq!(body["code"], "VALIDATION_ERROR");
    assert!(body["message"].as_str().unwrap().starts_with("Rule 1: give at least one criterion"), "{body}");
    assert!(world.saved.lock().unwrap().is_empty());
    assert_eq!(router_puts(&server).await, 0);
}

#[tokio::test]
async fn update_link_replaces_rules_and_an_empty_list_removes_them() {
    let world = World::default();
    let server = server().await;
    let mcp = world.service(&server).await;
    let link = world.my_link.id;

    let body = mcp.call("update_link", json!({ "link_id": link, "rules": app_store_rules() })).await.ok();
    assert_eq!(body["rules"].as_array().unwrap().len(), 2);
    assert_eq!(body["destination"], "https://me.test/spring-sale", "other fields stay");
    assert_eq!(body["tags"], json!(["campaign"]));

    let body = mcp.call("update_link", json!({ "link_id": link, "rules": [] })).await.ok();
    assert!(body.get("rules").is_none(), "{body}");
    assert_eq!(world.saved.lock().unwrap()[&link].policy, RoutingPolicy::Basic);
}

#[tokio::test]
async fn update_link_without_rules_keeps_them() {
    let mut world = World::default();
    world.my_link.policy = RoutingPolicy::Conditional {
        conditions: vec![ConditionalRouting {
            key: "mobile".into(),
            condition: serde_json::from_value(json!({ "os": { "eq": "iOS" } })).unwrap(),
            dest: Some("https://m.me.test".into()),
        }],
    };
    let server = server().await;
    let mcp = world.service(&server).await;
    let read = mcp.call("get_link", json!({ "link_id": world.my_link.id })).await.ok();
    assert_eq!(read["rules"], json!([{ "destination": "https://m.me.test", "operating_systems": ["iOS"] }]));

    mcp.call("update_link", json!({ "link_id": world.my_link.id, "tags": ["new"] })).await.ok();
    assert_eq!(world.saved.lock().unwrap()[&world.my_link.id].policy, world.my_link.policy);
}

#[tokio::test]
async fn update_link_leaves_other_kinds_of_routing_alone() {
    let mut world = World::default();
    world.my_link.policy = RoutingPolicy::Mirroring;
    let server = server().await;
    let body = world
        .service(&server).await
        .call("update_link", json!({ "link_id": world.my_link.id, "rules": [] }))
        .await
        .err();
    assert_eq!(body["code"], "VALIDATION_ERROR");
    assert!(body["message"].as_str().unwrap().contains("Mirroring"), "{body}");
    assert!(world.saved.lock().unwrap().is_empty());
}

// A system admin blocked the caller -----------------------------------------

#[tokio::test]
async fn a_blocked_user_is_refused_every_tool_with_account_suspended() {
    let world = World { blocked: true, ..World::default() };
    let server = server().await;
    let mcp = world.service(&server).await;
    for (tool, args) in [
        ("list_workspaces", json!({})),
        ("create_link", json!({ "destination": "https://me.test/x", "domain_id": world.my_domain.id })),
    ] {
        let (status, body) = mcp.http_call(tool, args).await;
        assert_eq!(status, 403, "{tool}");
        assert_eq!(body["code"], "ACCOUNT_SUSPENDED", "{tool}: {body}");
    }
    assert_eq!(router_puts(&server).await, 0, "nothing was created");
    assert!(world.saved.lock().unwrap().is_empty());
}

// The caller has not accepted the Terms ---------------------------------------

#[tokio::test]
async fn every_tool_sends_a_user_who_has_not_accepted_the_terms_to_the_dashboard() {
    let world = World { terms: Some("2027-01-15"), ..World::default() };
    let server = server().await;
    let mcp = world.service(&server).await;
    // Nothing can be listed before accepting, so the names come from a world
    // without Terms.
    let tools = World::default().service(&server).await.tools().await;
    assert!(!tools.is_empty());
    for tool in tools {
        let tool = tool["name"].as_str().unwrap();
        let (status, body) = mcp.http_call(tool, json!({})).await;
        assert_eq!(status, 403, "{tool}");
        assert_eq!(body["code"], "TERMS_NOT_ACCEPTED", "{tool}: {body}");
        assert!(body["message"].as_str().unwrap().contains(DASHBOARD), "{tool}: {body}");
    }
    assert_eq!(router_puts(&server).await, 0, "nothing was created");
    assert!(world.saved.lock().unwrap().is_empty());
}
