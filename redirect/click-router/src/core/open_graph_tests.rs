//! Link previews through the whole flow, with the modules in production order.

use std::sync::{Arc, Mutex};

use http::{HeaderMap, StatusCode};
use serde_json::Value;

use crate::{
    adapters::{
        memory::{
            routes_store::InMemoryRoutesStore, user_settings_store::InMemoryUserSettingsStore,
        },
        moka::{
            routes_cache::MokaRoutesCache,
            settings::{RoutesCacheSettings, UserSettingsCacheSettings},
            user_settings_cache::MokaUserSettingsCache,
        },
        uaparser::{settings::UAParser, user_agent_detector::UAParserUserAgentDetector},
        HitRegistrarType, LocationDetectorType, RequestType, ResponseType, RoutesCacheType,
        RoutesStoreType, UserAgentDetectorType, UserSettingsCacheType, UserSettingsStoreType,
    },
    core::{
        flow_router::{FlowRouter, FlowRouterResult, RequestData, ResponseData},
        modules::{
            blocked::BlockedModule, not_found::NotFoundModule, ConditionalModule, FlowModules,
            OpenGraphModule, RedirectOnlyModule,
        },
    },
    model::{
        expression::{Expression, UA},
        route::{BlockedReason, ConditionalRouting, RouteStatus, RoutingPolicy},
        Route, UserSettings,
    },
    settings::Redirect,
};

const CHROME: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";
const SLACK: &str = "Slackbot-LinkExpanding 1.0 (+https://api.slack.com/robots)";
const WHATSAPP: &str = "WhatsApp/2.23.20.0 A";
const DEST: &str = "https://shop.example.com/sale";

fn redirect_settings() -> Redirect {
    Redirect {
        index_url: "https://shortas.example/".into(),
        not_found_url: "https://shortas.example/not-found".into(),
        blocked_url: "https://shortas.example/blocked?reason={}".into(),
        qr_images_base_url: None,
        click_ids_enabled: false,
    }
}

fn preview_route() -> Route {
    let mut route = Route {
        switch: "main".into(),
        link: "localhost%2Fsale".into(),
        dest: Some(DEST.into()),
        ..Default::default()
    };
    route.properties.route_id = Some("route".into());
    route.properties.owner_id = Some("owner".into());
    route.properties.opengraph = true;
    route.properties.og_title = Some("Spring sale".into());
    route.properties.og_description = Some("Everything 20% off".into());
    route.properties.og_image_url = Some("https://cdn.example.com/card.png".into());
    route
}

/// The router as `App::with_default_modules` builds it, minus the modules that
/// need caches these tests don't use (ACME, Root, QR).
async fn router(routes: Vec<Route>, hits: Arc<Mutex<Vec<Value>>>) -> FlowRouter {
    let store = InMemoryRoutesStore::new();
    for route in routes {
        store.insert(&route.switch.clone(), &route.link.clone(), route).await;
    }
    let settings = InMemoryUserSettingsStore::new();
    settings.insert("owner", UserSettings::default()).await;
    let cache = RoutesCacheSettings { max_capacity: 10, time_to_live_minutes: 1, time_to_idle_minutes: 1 };

    FlowRouter::default(
        RoutesCacheType::Moka(MokaRoutesCache::new(RoutesStoreType::InMemory(store), cache)),
        UserSettingsCacheType::Moka(MokaUserSettingsCache::new(
            UserSettingsStoreType::InMemory(settings),
            UserSettingsCacheSettings { max_capacity: 10, time_to_live_minutes: 1, time_to_idle_minutes: 1 },
        )),
        UserAgentDetectorType::UAParser(UAParserUserAgentDetector::new(&UAParser {
            yaml: "../data/ua-parser/regexes.yaml".into(),
        })),
        LocationDetectorType::None(),
        HitRegistrarType::Recording(hits),
        vec![
            FlowModules::Blocked(BlockedModule::new(redirect_settings())),
            FlowModules::Conditional(ConditionalModule::new()),
            FlowModules::NotFound(NotFoundModule::new(redirect_settings())),
            FlowModules::OpenGraph(OpenGraphModule::new()),
            FlowModules::RedirectOnly(RedirectOnlyModule::new()),
        ],
    )
}

/// Requests `/{path}` with this user agent; the result and the hits recorded.
async fn fetch(routes: Vec<Route>, path: &str, user_agent: &str) -> (FlowRouterResult, Vec<Value>) {
    let hits = Arc::new(Mutex::new(vec![]));
    let router = router(routes, hits.clone()).await;
    let mut headers = HeaderMap::new();
    headers.insert("host", "localhost".parse().unwrap());
    headers.insert("user-agent", user_agent.parse().unwrap());
    let request = RequestType::Test(RequestData {
        uri: format!("/{path}").parse().unwrap(),
        headers,
        ..Default::default()
    });
    let response = ResponseType::Test(ResponseData::default());
    let result = router.handle(&request, &response).await.unwrap();
    let hits = hits.lock().unwrap().clone();
    (result, hits)
}

fn page(result: FlowRouterResult) -> String {
    match result {
        FlowRouterResult::Html(page, StatusCode::OK) => page,
        other => panic!("expected a preview page, got {other}"),
    }
}

/// A short description of a result, to compare what a crawler and a person get.
fn outcome(result: &FlowRouterResult) -> String {
    match result {
        FlowRouterResult::Html(..) => "preview page".into(),
        other => other.to_string(),
    }
}

#[tokio::test]
async fn crawlers_get_the_preview_page() {
    for crawler in [SLACK, WHATSAPP] {
        let (result, _) = fetch(vec![preview_route()], "sale", crawler).await;
        let page = page(result);
        assert!(page.contains(r#"<meta property="og:title" content="Spring sale">"#), "{crawler}");
        assert!(page.contains(r#"<meta property="og:description" content="Everything 20% off">"#));
        assert!(page.contains(r#"<meta property="og:image" content="https://cdn.example.com/card.png">"#));
        assert!(page.contains(r#"<meta property="og:url" content="https://localhost/sale">"#));
    }
}

#[tokio::test]
async fn people_are_redirected() {
    let (result, _) = fetch(vec![preview_route()], "sale", CHROME).await;
    assert!(matches!(result, FlowRouterResult::Redirect(ref dest, _) if dest == DEST), "{result}");
}

#[tokio::test]
async fn crawlers_are_redirected_when_opengraph_is_off() {
    let mut route = preview_route();
    route.properties.opengraph = false;
    let (result, _) = fetch(vec![route], "sale", SLACK).await;
    assert!(matches!(result, FlowRouterResult::Redirect(ref dest, _) if dest == DEST), "{result}");
}

#[tokio::test]
async fn a_route_without_a_title_is_redirected() {
    // The API refuses this, but routes are read from a store it doesn't own.
    let mut route = preview_route();
    route.properties.og_title = Some("  ".into());
    let (result, _) = fetch(vec![route], "sale", SLACK).await;
    assert!(matches!(result, FlowRouterResult::Redirect(..)), "{result}");
}

#[tokio::test]
async fn a_conditional_routes_preview_comes_from_the_short_link() {
    let mut main = preview_route();
    main.policy = RoutingPolicy::Conditional(vec![ConditionalRouting {
        key: "branch".into(),
        condition: Expression { ua: Some(UA::EQ("Chrome".into())), ..Default::default() },
    }]);
    let branch = Route {
        switch: "branch".into(),
        link: main.link.clone(),
        dest: Some("https://shop.example.com/branch".into()),
        ..Default::default()
    };
    // The branch is taken: a person goes to its destination.
    let (person, _) = fetch(vec![main.clone(), branch.clone()], "sale", CHROME).await;
    assert!(matches!(person, FlowRouterResult::Redirect(ref d, _) if d == "https://shop.example.com/branch"), "{person}");

    let (result, _) = fetch(vec![main, branch], "sale", SLACK).await;
    let page = page(result);
    assert!(page.contains(r#"<meta property="og:title" content="Spring sale">"#));
    assert!(page.contains(r#"href="https://shop.example.com/sale""#), "{page}");
}

#[tokio::test]
async fn a_preview_fetch_is_not_a_click() {
    let (result, hits) = fetch(vec![preview_route()], "sale", SLACK).await;
    assert!(matches!(result, FlowRouterResult::Html(..)));
    assert!(hits.is_empty(), "{hits:?}");

    let (result, hits) = fetch(vec![preview_route()], "sale", CHROME).await;
    assert!(matches!(result, FlowRouterResult::Redirect(..)));
    assert_eq!(hits.len(), 1);
}

#[tokio::test]
async fn routes_that_do_not_redirect_get_no_preview() {
    let mut blocked = preview_route();
    blocked.status = RouteStatus::Blocked(BlockedReason::Resoned("malware".into()));
    // The API serves a route suspended by its owner's plan as blocked, with
    // this reason (see `served` in the API's route service).
    let mut suspended = preview_route();
    suspended.status = RouteStatus::Blocked(BlockedReason::Resoned("plan".into()));

    // A route a system admin disabled, or whose Owner is blocked.
    let mut disabled = preview_route();
    disabled.status = RouteStatus::Blocked(BlockedReason::Resoned("admin".into()));

    for (name, routes, path) in [
        ("blocked", vec![blocked], "sale"),
        ("suspended by plan", vec![suspended], "sale"),
        ("disabled by an admin", vec![disabled], "sale"),
        ("unknown link", vec![preview_route()], "nothing-here"),
    ] {
        let (crawler, _) = fetch(routes.clone(), path, SLACK).await;
        let (person, _) = fetch(routes, path, CHROME).await;
        assert!(!matches!(crawler, FlowRouterResult::Html(..)), "{name}: {crawler}");
        assert_eq!(outcome(&crawler), outcome(&person), "{name}");
        assert!(!outcome(&crawler).contains("Spring sale"), "{name}");
    }
}

/// A route disabled by a system admin goes to the blocked page with the
/// `admin` reason, for people and crawlers alike, and is never redirected.
#[tokio::test]
async fn admin_blocked_routes_get_the_blocked_page_with_the_admin_reason() {
    let mut disabled = preview_route();
    disabled.status = RouteStatus::Blocked(BlockedReason::Resoned("admin".into()));
    for user_agent in [CHROME, SLACK] {
        let (result, _) = fetch(vec![disabled.clone()], "sale", user_agent).await;
        match result {
            FlowRouterResult::Proxied(uri, status) => {
                assert_eq!(uri.to_string(), "https://shortas.example/blocked?reason=admin");
                assert_eq!(status, StatusCode::GONE);
            }
            other => panic!("expected the blocked page, got {other}"),
        }
    }
}
