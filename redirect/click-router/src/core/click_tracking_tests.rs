//! Requests through the whole flow, with the modules that decide on tracking.

use std::{
    collections::HashSet,
    net::SocketAddr,
    sync::{Arc, Mutex},
};

use http::{HeaderMap, Method};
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
        geo_ip::{geo_ip_location_detector::GeoIPLocationDetector, settings::GeoIP},
        uaparser::{settings::UAParser, user_agent_detector::UAParserUserAgentDetector},
        HitRegistrarType, LocationDetectorType, RequestType, ResponseType, RoutesCacheType,
        RoutesStoreType, UserAgentDetectorType, UserSettingsCacheType, UserSettingsStoreType,
    },
    core::{
        client_address::TrustedProxies,
        flow_router::{FlowRouter, FlowRouterResult, RequestData, ResponseData},
        modules::{ConditionalModule, FlowModules, RedirectOnlyModule},
    },
    model::{
        expression::{Country as CountryRule, Expression, RND, UA},
        route::{ConditionalRouting, DestinationFormat, RoutingPolicy},
        user_settings::SKIP_TRACKING,
        Route, UserSettings,
    },
};

const FIREFOX: &str = "Mozilla/5.0 (X11; Linux x86_64; rv:126.0) Gecko/20100101 Firefox/126.0";
const GOOGLEBOT: &str = "Mozilla/5.0 (compatible; Googlebot/2.1; +http://www.google.com/bot.html)";
const DEST: &str = "https://a.com/p?x=1&x=2#top";

struct Setup {
    route: Route,
    extra: Vec<Route>,
    settings: UserSettings,
    settings_fail: bool,
    enabled: bool,
    method: Method,
    user_agent: &'static str,
    referer: Option<&'static str>,
    /// The connection's address.
    peer: Option<&'static str>,
    headers: Vec<(&'static str, &'static str)>,
    trusted_proxies: Vec<&'static str>,
    /// Detect countries from the bundled GeoIP database.
    geo_ip: bool,
}

impl Default for Setup {
    fn default() -> Self {
        Self {
            route: route("test", DEST),
            extra: vec![],
            settings: UserSettings::default(),
            settings_fail: false,
            enabled: true,
            method: Method::GET,
            user_agent: FIREFOX,
            referer: None,
            peer: None,
            headers: vec![],
            trusted_proxies: vec![],
            geo_ip: false,
        }
    }
}

fn route(path: &str, dest: &str) -> Route {
    let mut route = Route {
        switch: "main".into(),
        link: format!("localhost%2F{path}"),
        dest: Some(dest.into()),
        ..Default::default()
    };
    route.properties.route_id = Some("route".into());
    route.properties.owner_id = Some("owner".into());
    route.properties.workspace_id = Some("workspace".into());
    route.properties.track_conversions = true;
    route
}

impl Setup {
    async fn router(&self, hits: Arc<Mutex<Vec<Value>>>) -> FlowRouter {
        let routes = InMemoryRoutesStore::new();
        for route in self.extra.iter().chain([&self.route]) {
            routes.insert(&route.switch, &route.link, route.clone()).await;
        }
        let settings = InMemoryUserSettingsStore::new();
        settings.insert("owner", self.settings.clone()).await;

        FlowRouter::default(
            RoutesCacheType::Moka(MokaRoutesCache::new(
                RoutesStoreType::InMemory(routes),
                RoutesCacheSettings {
                    max_capacity: 10,
                    time_to_live_minutes: 1,
                    time_to_idle_minutes: 1,
                },
            )),
            UserSettingsCacheType::Moka(MokaUserSettingsCache::new(
                if self.settings_fail {
                    UserSettingsStoreType::Failing
                } else {
                    UserSettingsStoreType::InMemory(settings)
                },
                UserSettingsCacheSettings {
                    max_capacity: 10,
                    time_to_live_minutes: 1,
                    time_to_idle_minutes: 1,
                },
            )),
            UserAgentDetectorType::UAParser(UAParserUserAgentDetector::new(&UAParser {
                yaml: "../data/ua-parser/regexes.yaml".into(),
            })),
            if self.geo_ip {
                LocationDetectorType::GeoIP(GeoIPLocationDetector::new(&GeoIP {
                    mmdb: "../data/geo-ip/GeoLite2-Country.mmdb".into(),
                }).unwrap())
            } else {
                LocationDetectorType::None()
            },
            HitRegistrarType::Recording(hits),
            vec![
                FlowModules::Conditional(ConditionalModule::new()),
                FlowModules::RedirectOnly(RedirectOnlyModule::new()),
            ],
        )
        .with_click_ids(self.enabled)
        .with_trusted_proxies(
            TrustedProxies::parse(
                &self.trusted_proxies.iter().map(|p| p.to_string()).collect::<Vec<_>>(),
            )
            .unwrap(),
        )
    }

    async fn send(&self, router: &FlowRouter) -> String {
        let mut headers = HeaderMap::new();
        headers.insert("host", "localhost".parse().unwrap());
        headers.insert("user-agent", self.user_agent.parse().unwrap());
        if let Some(referer) = self.referer {
            headers.insert("referer", referer.parse().unwrap());
        }
        for (name, value) in &self.headers {
            headers.append(*name, value.parse().unwrap());
        }
        let request = RequestType::Test(RequestData {
            uri: "/test".parse().unwrap(),
            method: self.method.clone(),
            headers,
            remote_addr: self.peer.map(|p| SocketAddr::new(p.parse().unwrap(), 443)),
            ..Default::default()
        });
        let response = ResponseType::Test(ResponseData::default());
        match router.handle(&request, &response).await.unwrap() {
            FlowRouterResult::Redirect(location, _) => location,
            other => panic!("expected a redirect, got {other}"),
        }
    }

    /// The redirect location and the recorded hit.
    async fn open(self) -> (String, Option<Value>) {
        let hits = Arc::new(Mutex::new(vec![]));
        let router = self.router(hits.clone()).await;
        let location = self.send(&router).await;
        let hit = hits.lock().unwrap().pop();
        (location, hit)
    }
}

fn assert_recorded_without_id(opened: (String, Option<Value>), dest: &str) {
    let (location, hit) = opened;
    let hit = hit.expect("a click");
    assert_eq!(location, dest);
    assert_eq!(hit["trackable"], false);
    assert_eq!(hit["data"]["Click"]["dest"], dest);
}

#[tokio::test]
async fn covered_route_gets_the_recorded_click_id() {
    let (location, hit) = Setup::default().open().await;
    let hit = hit.unwrap();
    let id = hit["id"].as_str().unwrap();

    assert!(ulid::Ulid::from_string(id).is_ok());
    assert_eq!(location, format!("https://a.com/p?x=1&x=2&shortas_cid={id}#top"));
    assert_eq!(hit["trackable"], true);
    assert_eq!(hit["data"]["Click"]["dest"], DEST);
}

#[tokio::test]
async fn existing_click_id_is_replaced() {
    let (location, hit) = Setup {
        route: route("test", "https://a.com/?shortas_cid=old&x=1"),
        ..Default::default()
    }
    .open()
    .await;
    let hit = hit.unwrap();
    let id = hit["id"].as_str().unwrap();
    assert_eq!(location, format!("https://a.com/?x=1&shortas_cid={id}"));
}

#[tokio::test]
async fn uncovered_and_opted_out_routes_are_unchanged() {
    let mut uncovered = route("test", DEST);
    uncovered.properties.track_conversions = false;
    let mut opted_out = route("test", DEST);
    opted_out.properties.conversion_opt_out = true;

    for route in [uncovered, opted_out] {
        let opened = Setup { route, ..Default::default() }.open().await;
        assert_recorded_without_id(opened, DEST);
    }
}

#[tokio::test]
async fn bots_native_destinations_and_the_setting_prevent_the_id() {
    let opened = Setup { user_agent: GOOGLEBOT, ..Default::default() }.open().await;
    assert_recorded_without_id(opened, DEST);

    let mut native = route("test", "myapp://open?x=1");
    native.dest_format = DestinationFormat::Native;
    let opened = Setup { route: native, ..Default::default() }.open().await;
    assert_recorded_without_id(opened, "myapp://open?x=1");

    let opened = Setup { enabled: false, ..Default::default() }.open().await;
    assert_recorded_without_id(opened, DEST);
}

#[tokio::test]
async fn unparseable_destination_is_unchanged() {
    for dest in ["not a url", "https://a.com/a b", "https://a.com:99999/"] {
        let opened = Setup { route: route("test", dest), ..Default::default() }.open().await;
        assert_recorded_without_id(opened, dest);
    }
}

#[tokio::test]
async fn requests_that_are_not_recorded_are_still_redirected() {
    let skip = UserSettings { skip: vec![SKIP_TRACKING.into()], ..Default::default() };
    let overflow = UserSettings { overflow: true, ..Default::default() };
    let mut ownerless = route("test", DEST);
    ownerless.properties.owner_id = None;

    for setup in [
        Setup { settings: skip, ..Default::default() },
        Setup { settings: overflow, ..Default::default() },
        Setup { method: Method::HEAD, ..Default::default() },
        Setup { route: ownerless, ..Default::default() },
        Setup { settings_fail: true, ..Default::default() },
    ] {
        let (location, hit) = setup.open().await;
        assert_eq!(location, DEST);
        assert!(hit.is_none());
    }
}

#[tokio::test]
async fn unrecorded_requests_with_debug_tracing_are_redirected() {
    let mut debug = route("test", DEST);
    debug.properties.allow_debug = true;
    let opened = Setup { route: debug, method: Method::HEAD, ..Default::default() };
    assert_eq!(opened.open().await.0, DEST);
}

#[tokio::test]
async fn conditional_destination_gets_the_id() {
    let mut conditional = route("test", "https://default.com");
    conditional.policy = RoutingPolicy::Conditional(vec![ConditionalRouting {
        key: "firefox".into(),
        condition: Expression {
            ua: Some(UA::EQ("Firefox".into())),
            ..Default::default()
        },
    }]);
    let mut target = route("test", "https://b.com/?y=1#f");
    target.switch = "firefox".into();
    // Coverage belongs to the link that was opened
    target.properties.track_conversions = false;

    let (location, hit) = Setup { route: conditional, extra: vec![target], ..Default::default() }
        .open()
        .await;
    let hit = hit.unwrap();
    let id = hit["id"].as_str().unwrap();
    assert_eq!(location, format!("https://b.com/?y=1&shortas_cid={id}#f"));
    assert_eq!(hit["data"]["Click"]["dest"], "https://b.com/?y=1#f");
}

#[tokio::test]
async fn clicks_record_only_the_referrer_host() {
    let (_, hit) = Setup {
        referer: Some("https://www.News.example.com/story?id=7#top"),
        ..Default::default()
    }
    .open()
    .await;
    let hit = hit.unwrap();
    assert_eq!(hit["referrer_host"], "news.example.com");
    let json = hit.to_string();
    assert!(!json.contains("story") && !json.contains("id=7"), "{json}");

    for referer in [None, Some("not a url")] {
        let (_, hit) = Setup { referer, ..Default::default() }.open().await;
        assert_eq!(hit.unwrap()["referrer_host"], "", "{referer:?}");
    }
}

#[tokio::test]
async fn debug_routes_log_only_the_referrer_host() {
    let mut debug = route("test", DEST);
    debug.properties.allow_debug = true;
    let (_, hit) = Setup {
        route: debug,
        referer: Some("https://news.example.com/private/path?token=secret"),
        ..Default::default()
    }
    .open()
    .await;
    // The recorded hit is what the debug trace logs and sends on.
    let json = hit.unwrap().to_string();
    assert!(json.contains("\"referrer_host\":\"news.example.com\""), "{json}");
    assert!(!json.contains("private") && !json.contains("secret"), "{json}");
}

fn branch(key: &str, condition: Expression, dest: &str) -> (ConditionalRouting, Route) {
    let mut target = route("test", dest);
    target.switch = key.into();
    target.properties.route_id = None;
    (ConditionalRouting { key: key.into(), condition }, target)
}

#[tokio::test]
async fn random_split_records_the_branch_that_served_each_click() {
    // Each rnd condition draws its own number in 0..100, so a 50/50 split is
    // one branch taking half the draws and the route's own destination.
    let half = Expression { rnd: Some(RND::LT(50)), ..Default::default() };
    let (b, route_b) = branch("cond-0", half, "https://b.example/");
    let mut split = route("test", "https://a.example/");
    split.policy = RoutingPolicy::Conditional(vec![b]);
    let setup = Setup { route: split, extra: vec![route_b], ..Default::default() };

    let hits = Arc::new(Mutex::new(vec![]));
    let router = setup.router(hits.clone()).await;
    for _ in 0..200 {
        setup.send(&router).await;
    }
    let hits = hits.lock().unwrap();
    let mut seen = HashSet::new();
    for hit in hits.iter() {
        let variant = hit["variant"].as_str().unwrap();
        let dest = hit["data"]["Click"]["dest"].as_str().unwrap();
        match variant {
            "_default" => assert_eq!(dest, "https://a.example/"),
            "cond-0" => assert_eq!(dest, "https://b.example/"),
            other => panic!("unexpected variant {other}"),
        }
        // Counted under the parent route
        assert_eq!(hit["route"]["id"], "route");
        seen.insert(variant.to_string());
    }
    assert_eq!(hits.len(), 200);
    assert_eq!(seen.len(), 2, "both branches should serve some of 200 clicks");
}

#[tokio::test]
async fn conditional_route_without_a_match_records_the_default_variant() {
    let chrome = Expression { ua: Some(UA::EQ("Chrome".into())), ..Default::default() };
    let (rule, target) = branch("chrome", chrome, "https://b.com/");
    let mut conditional = route("test", "https://default.com/");
    conditional.policy = RoutingPolicy::Conditional(vec![rule]);

    let (location, hit) =
        Setup { route: conditional, extra: vec![target], ..Default::default() }.open().await;
    let hit = hit.unwrap();
    assert!(location.starts_with("https://default.com/"));
    assert_eq!(hit["variant"], "_default");
}

#[tokio::test]
async fn plain_routes_record_no_variant() {
    let (_, hit) = Setup::default().open().await;
    assert_eq!(hit.unwrap()["variant"], "");
}

#[tokio::test]
async fn ids_differ_across_instances() {
    let hits = Arc::new(Mutex::new(vec![]));
    let setup = Setup::default();
    for _ in 0..4 {
        let router = setup.router(hits.clone()).await;
        for _ in 0..2_000 {
            setup.send(&router).await;
        }
    }
    let hits = hits.lock().unwrap();
    let ids: HashSet<_> = hits.iter().map(|hit| hit["id"].as_str().unwrap()).collect();
    assert_eq!(ids.len(), 8_000);
}

// Strato in Germany and SoftBank in Japan, per the bundled GeoLite2 data.
const GERMAN: &str = "85.214.132.117";
const JAPANESE: &str = "126.0.0.1";

/// A route sending Japanese visitors to its `jp` branch.
fn for_japan() -> (Route, Route) {
    let japan = Expression { country: Some(CountryRule::EQ("JP".into())), ..Default::default() };
    let (rule, target) = branch("jp", japan, "https://jp.example/");
    let mut route = route("test", "https://everyone.example/");
    route.policy = RoutingPolicy::Conditional(vec![rule]);
    (route, target)
}

#[tokio::test]
async fn forged_forwarding_header_changes_neither_address_nor_country() {
    let (route, target) = for_japan();
    let (location, hit) = Setup {
        route,
        extra: vec![target],
        peer: Some(GERMAN),
        headers: vec![("x-forwarded-for", JAPANESE)],
        geo_ip: true,
        ..Default::default()
    }
    .open()
    .await;
    assert!(location.starts_with("https://everyone.example/"), "{location}");
    let hit = hit.unwrap();
    assert_eq!(hit["ip"], GERMAN);
    assert_eq!(hit["variant"], "_default");
}

#[tokio::test]
async fn trusted_load_balancer_forwards_address_and_country() {
    let (route, target) = for_japan();
    let (location, hit) = Setup {
        route,
        extra: vec![target],
        peer: Some("10.1.0.5"),
        headers: vec![("x-forwarded-for", JAPANESE)],
        trusted_proxies: vec!["10.1.0.0/16"],
        geo_ip: true,
        ..Default::default()
    }
    .open()
    .await;
    assert!(location.starts_with("https://jp.example/"), "{location}");
    let hit = hit.unwrap();
    assert_eq!(hit["ip"], JAPANESE);
    assert_eq!(hit["variant"], "jp");
}

#[tokio::test]
async fn debug_address_counts_only_on_debug_routes() {
    let debug = |allow_debug: bool| {
        let mut route = route("test", DEST);
        route.properties.allow_debug = allow_debug;
        Setup {
            route,
            peer: Some(GERMAN),
            headers: vec![("x_debug_ip", JAPANESE)],
            ..Default::default()
        }
    };
    let (_, hit) = debug(false).open().await;
    assert_eq!(hit.unwrap()["ip"], GERMAN);
    let (_, hit) = debug(true).open().await;
    assert_eq!(hit.unwrap()["ip"], JAPANESE);
}

const IPHONE: &str = "Mozilla/5.0 (iPhone; CPU iPhone OS 17_5 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/17.5 Mobile/15E148 Safari/604.1";
const MAC: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/17.5 Safari/605.1.15";

/// Whether a stored condition sends this visitor to its destination.
async fn matches(condition: Value, setup: Setup) -> bool {
    let (rule, target) = branch("cond-0", serde_json::from_value(condition).unwrap(), "https://b.com/");
    let mut conditional = route("test", "https://default.com/");
    conditional.policy = RoutingPolicy::Conditional(vec![rule]);
    let (location, _) = Setup { route: conditional, extra: vec![target], ..setup }.open().await;
    location.starts_with("https://b.com/")
}

#[tokio::test]
async fn a_device_rule_alone_knows_the_kind_of_device() {
    // The kind also needs the system and browser, which only this rule loads.
    let mobile = serde_json::json!({ "device": { "eq": "Mobile" } });
    assert!(matches(mobile.clone(), Setup { user_agent: IPHONE, ..Default::default() }).await);
    assert!(!matches(mobile, Setup { user_agent: MAC, ..Default::default() }).await);
}

#[tokio::test]
async fn every_rule_of_a_condition_must_match() {
    let language = |value| Setup { headers: vec![("accept-language", value)], ..Default::default() };
    let both = serde_json::json!({ "os": { "eq": "Linux" }, "lang": { "eq": "de" } });
    assert!(matches(both.clone(), language("de-AT,en;q=0.5")).await);
    assert!(!matches(both, language("en")).await);

    let any = serde_json::json!({ "default_operator": "Or", "os": { "eq": "Linux" }, "lang": { "eq": "de" } });
    assert!(matches(any.clone(), language("en")).await);
    assert!(!matches(any, Setup { user_agent: MAC, ..language("en") }).await);

    // Emptied conditions are stored; they must not catch everyone.
    for empty in ["{}", r#"{"default_operator":"And"}"#, r#"{"default_operator":"Or"}"#] {
        assert!(!matches(serde_json::from_str(empty).unwrap(), Setup::default()).await, "{empty}");
    }
}

#[tokio::test]
async fn odd_languages_and_values_do_not_stop_a_redirect() {
    for value in ["x", "*", "", ";q=", "d"] {
        let setup = Setup { headers: vec![("accept-language", value)], ..Default::default() };
        assert!(!matches(serde_json::json!({ "lang": { "eq": "de" } }), setup).await, "{value}");
    }
    for condition in [
        serde_json::json!({ "ua": { "starts": "Ж" } }),
        serde_json::json!({ "ua": { "ends": "a much longer name than any browser has" } }),
        serde_json::json!({ "date": { "eq": "soon" } }),
    ] {
        assert!(!matches(condition, Setup::default()).await);
    }
}
