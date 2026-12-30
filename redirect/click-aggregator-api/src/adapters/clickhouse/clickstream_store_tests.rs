//! The `click-analytics` scenarios, against a real ClickHouse.
//!
//! Needs ClickHouse with the migrations applied:
//! `CONVERSIONS_CLICKHOUSE_URL`, `_USER`, `_PASSWORD` and `_DATABASE`.
//! Run with `cargo test -p click-aggregator-api -- --ignored`.
//!
//! Each test writes to a workspace of its own, so tests can share a database.
//! Dates are relative to today, so the 6-month TTL never catches them.

use chrono::{Duration, NaiveDate, Utc};

use super::clickstream_store::ClickHouseClickStreamStore;
use crate::core::clickstream_store::ClickStreamStore;
use crate::model::clickstream::ClickStreamQuery;

struct Db {
    store: ClickHouseClickStreamStore,
    http: reqwest::Client,
    url: String,
    user: String,
    password: String,
    database: String,
    workspace: String,
}

/// One kind of click, inserted `n` times by `Db::clicks`.
struct Clicks<'a> {
    n: u64,
    /// Days before today
    days_ago: i64,
    route: &'a str,
    /// SQL for the IP of click `number`, e.g. `'10.0.0.1'` or `toString(number)`
    ip: &'a str,
    country: &'a str,
    /// SQL for the city of click `number`
    city: &'a str,
    is_bot: bool,
    dest: &'a str,
    browser: (&'a str, &'a str),
    /// UTC hour of the day the clicks are made in
    hour: u32,
    /// Stored as given; "_unrecorded" is a click from before they were recorded
    referrer: &'a str,
    in_app: &'a str,
    variant: &'a str,
}

impl Default for Clicks<'_> {
    fn default() -> Self {
        Self {
            n: 1,
            days_ago: 3,
            route: "r1",
            ip: "'10.0.0.1'",
            country: "DE",
            city: "'Berlin'",
            is_bot: false,
            dest: "https://a.example",
            browser: ("Chrome", "120"),
            hour: 12,
            referrer: "_unrecorded",
            in_app: "_unrecorded",
            variant: "_unrecorded",
        }
    }
}

fn day(days_ago: i64) -> NaiveDate {
    (Utc::now() - Duration::days(days_ago)).date_naive()
}

impl Db {
    fn new() -> Self {
        let var = |name: &str| std::env::var(format!("CONVERSIONS_CLICKHOUSE_{name}")).unwrap();
        let (url, user, password, database) = (var("URL"), var("USER"), var("PASSWORD"), var("DATABASE"));
        Self {
            store: ClickHouseClickStreamStore::new(&url, &user, &password, &database).unwrap(),
            http: reqwest::Client::new(),
            url,
            user,
            password,
            database,
            workspace: format!("analytics-test-{}", rand::random::<u64>()),
        }
    }

    fn ws(&self) -> Option<&str> {
        Some(&self.workspace)
    }

    async fn run(&self, sql: &str, params: &[(&str, String)]) -> String {
        let mut query: Vec<(String, String)> = vec![("database".into(), self.database.clone())];
        query.extend(params.iter().map(|(k, v)| (format!("param_{k}"), v.clone())));
        let response = self
            .http
            .post(&self.url)
            .header("X-ClickHouse-User", &self.user)
            .header("X-ClickHouse-Key", &self.password)
            .query(&query)
            .body(sql.to_string())
            .send()
            .await
            .unwrap();
        let status = response.status();
        let text = response.text().await.unwrap();
        assert!(status.is_success(), "{sql}: {text}");
        text
    }

    /// Inserts `c` in one INSERT, so in one batch, into this test's workspace.
    async fn clicks(&self, c: Clicks<'_>) {
        self.clicks_in(&self.workspace, c).await;
    }

    async fn clicks_in(&self, workspace: &str, c: Clicks<'_>) {
        let sql = format!(
            "INSERT INTO click_stream (id, owner_id, creator_id, route_id, workspace_id, created, dest, ip,
                continent, country, location, os_family, os_version, user_agent_family, user_agent_version,
                device_brand, device_family, device_model, session_first, session_clicks, is_unique, is_bot, is_trackable,
                referrer_host, in_app, variant)
             SELECT toString(generateUUIDv4()), 'owner', 'creator', {{route:String}}, {{ws:String}},
                toDateTime64({{day:String}}, 3, 'UTC') + toIntervalHour({{hour:UInt32}}) + toIntervalMillisecond(number),
                {{dest:String}}, {ip}, 'EU', {{country:String}}, {city}, 'iOS', '17', {{browser:String}}, {{version:String}},
                'Apple', 'iPhone', 'iPhone', toDateTime64(0, 3), 0, 0, {{bot:UInt8}}, 0,
                {{referrer:String}}, {{in_app:String}}, {{variant:String}}
             FROM numbers({{n:UInt64}})",
            ip = c.ip,
            city = c.city
        );
        self.run(
            &sql,
            &[
                ("route", c.route.into()),
                ("ws", workspace.into()),
                ("day", day(c.days_ago).to_string()),
                ("dest", c.dest.into()),
                ("country", c.country.into()),
                ("browser", c.browser.0.into()),
                ("version", c.browser.1.into()),
                ("bot", u8::from(c.is_bot).to_string()),
                ("n", c.n.to_string()),
                ("hour", c.hour.to_string()),
                ("referrer", c.referrer.into()),
                ("in_app", c.in_app.into()),
                ("variant", c.variant.into()),
            ],
        )
        .await;
    }

    /// Merges every part of the aggregate tables, as background merges would.
    async fn merge(&self) {
        for table in [
            "clicks_daily", "clicks_hourly", "clicks_browser_daily", "clicks_destinations_daily", "clicks_geo_daily",
            "clicks_sources_daily", "clicks_variants_daily",
        ] {
            self.run(&format!("OPTIMIZE TABLE {table} FINAL"), &[]).await;
        }
    }

    fn week(&self) -> (String, String) {
        (day(9).to_string(), day(0).to_string())
    }
}

/// Spec: Click totals are exact — totals over many batches.
#[tokio::test]
#[ignore]
async fn totals_over_many_batches_are_exact_before_and_after_merges() {
    let db = Db::new();
    for _ in 0..50 {
        db.clicks(Clicks { n: 200, ip: "toString(number)", ..Default::default() }).await;
    }
    let (from, to) = db.week();
    let total = |stats: Vec<crate::dto::clickstream_dto::DailyStatsDto>| stats.iter().map(|d| d.total_clicks).sum::<u64>();
    let before = total(db.store.get_daily_stats(None, db.ws(), Some("r1"), Some(&from), Some(&to)).await.unwrap());
    db.merge().await;
    let after = total(db.store.get_daily_stats(None, db.ws(), Some("r1"), Some(&from), Some(&to)).await.unwrap());
    assert_eq!((before, after), (10_000, 10_000));
}

/// Spec: Click totals are exact — bot and human split.
#[tokio::test]
#[ignore]
async fn bot_and_human_clicks_split_exactly() {
    let db = Db::new();
    db.clicks(Clicks { n: 260, ..Default::default() }).await;
    db.clicks(Clicks { n: 40, is_bot: true, ..Default::default() }).await;
    let (from, to) = db.week();
    let routes = db.store.get_route_performance(None, db.ws(), None, Some(&from), Some(&to), None).await.unwrap();
    assert_eq!(routes.len(), 1);
    assert_eq!((routes[0].total_clicks, routes[0].bot_clicks, routes[0].human_clicks), (300, 40, 260));
    let hourly = db.store.get_hourly_stats(None, db.ws(), None, None, None).await.unwrap();
    assert_eq!(hourly.iter().map(|h| (h.bot_clicks, h.human_clicks)).fold((0, 0), |a, b| (a.0 + b.0, a.1 + b.1)), (40, 260));
}

/// Spec: Unique counts are not inflated — same visitor on several days.
#[tokio::test]
#[ignore]
async fn one_visitor_on_seven_days_is_one_unique_ip() {
    let db = Db::new();
    for days_ago in 1..=7 {
        db.clicks(Clicks { days_ago, ..Default::default() }).await;
    }
    let (from, to) = db.week();
    let geo = db.store.get_geographic_stats(None, db.ws(), Some("r1"), Some(&from), Some(&to)).await.unwrap();
    assert_eq!((geo.len(), geo[0].total_clicks, geo[0].unique_ips), (1, 7, 1));
    let traffic = db.store.get_traffic_type_stats(None, db.ws(), Some("r1"), None, None).await.unwrap();
    assert_eq!(traffic.iter().map(|t| t.unique_ips).sum::<u64>(), 1);
}

/// Spec: Unique counts are not inflated — same visitor across batches.
#[tokio::test]
#[ignore]
async fn one_visitor_over_twenty_batches_is_one_unique_ip() {
    let db = Db::new();
    for _ in 0..20 {
        db.clicks(Clicks::default()).await;
    }
    let (from, to) = db.week();
    for _ in 0..2 {
        let daily = db.store.get_daily_stats(None, db.ws(), Some("r1"), Some(&from), Some(&to)).await.unwrap();
        assert_eq!((daily.len(), daily[0].total_clicks, daily[0].unique_ips), (1, 20, 1));
        db.merge().await;
    }
}

/// Spec: Country statistics ignore cities — several cities in one country.
#[tokio::test]
#[ignore]
async fn cities_of_a_country_are_counted_as_one_country() {
    let db = Db::new();
    for (n, country, city) in [(30, "DE", "'Berlin'"), (12, "DE", "'Munich'"), (8, "DE", "'_unknown'"), (40, "FR", "'Paris'")] {
        db.clicks(Clicks { n, country, city, ..Default::default() }).await;
    }
    for _ in 0..2 {
        let geo = db.store.get_geographic_stats(None, db.ws(), Some("r1"), None, None).await.unwrap();
        let rows: Vec<_> = geo.iter().map(|g| (g.country.as_str(), g.location.as_deref(), g.total_clicks)).collect();
        assert_eq!(rows, [("DE", None, 50), ("FR", None, 40)]);
        db.merge().await;
    }
    let raw = db.run("SELECT DISTINCT location FROM click_stream WHERE workspace_id = {ws:String} ORDER BY location", &[("ws", db.workspace.clone())]).await;
    assert_eq!(raw, "Berlin\nMunich\nParis\n_unknown\n", "raw clicks keep their cities");
}

/// Spec: Country statistics ignore cities — many cities.
#[tokio::test]
#[ignore]
async fn many_cities_do_not_hide_a_small_country() {
    let db = Db::new();
    db.clicks(Clicks { n: 1_500, city: "concat('City ', toString(number % 150))", ..Default::default() }).await;
    db.clicks(Clicks { n: 5, country: "PT", city: "'_unknown'", ..Default::default() }).await;
    let geo = db.store.get_geographic_stats(None, db.ws(), None, None, None).await.unwrap();
    let rows: Vec<_> = geo.iter().map(|g| (g.country.as_str(), g.total_clicks)).collect();
    assert_eq!(rows, [("DE", 1_500), ("PT", 5)]);
}

/// Spec: Country statistics ignore cities — visitor seen in two cities.
#[tokio::test]
#[ignore]
async fn a_visitor_in_two_cities_is_one_unique_ip() {
    let db = Db::new();
    for city in ["'Berlin'", "'Munich'"] {
        db.clicks(Clicks { city, ..Default::default() }).await;
    }
    let geo = db.store.get_geographic_stats(None, db.ws(), None, None, None).await.unwrap();
    assert_eq!((geo.len(), geo[0].total_clicks, geo[0].unique_ips), (1, 2, 1));
}

/// Spec: Unique counts are not inflated — large audience, within 2%.
#[tokio::test]
#[ignore]
async fn a_large_audience_is_counted_within_two_percent() {
    let db = Db::new();
    for batch in 0..4 {
        let ip = format!("toString({batch} * 25000 + number)");
        db.clicks(Clicks { n: 25_000, days_ago: batch + 1, ip: &ip, ..Default::default() }).await;
    }
    let (from, to) = (day(30).to_string(), day(0).to_string());
    let geo = db.store.get_geographic_stats(None, db.ws(), None, Some(&from), Some(&to)).await.unwrap();
    let ips = geo[0].unique_ips;
    assert!((98_000..=102_000).contains(&ips), "{ips}");
}

/// Spec: Breakdowns keep every dimension value — browser versions.
#[tokio::test]
#[ignore]
async fn browser_versions_stay_separate_after_merges() {
    let db = Db::new();
    db.clicks(Clicks { n: 30, browser: ("Chrome", "120"), ..Default::default() }).await;
    db.clicks(Clicks { n: 20, browser: ("Chrome", "121"), ..Default::default() }).await;
    db.merge().await;
    let (from, to) = db.week();
    let mut browsers: Vec<(Option<String>, u64)> = db
        .store
        .get_browser_stats(None, db.ws(), Some("r1"), Some(&from), Some(&to))
        .await
        .unwrap()
        .into_iter()
        .map(|b| (b.user_agent_version, b.total_clicks))
        .collect();
    browsers.sort();
    assert_eq!(browsers, vec![(Some("120".into()), 30), (Some("121".into()), 20)]);
}

/// Spec: Breakdowns keep every dimension value — destinations.
#[tokio::test]
#[ignore]
async fn destinations_stay_separate_after_merges() {
    let db = Db::new();
    db.clicks(Clicks { n: 10, dest: "https://a.example", ..Default::default() }).await;
    db.clicks(Clicks { n: 5, dest: "https://b.example", ..Default::default() }).await;
    db.merge().await;
    let (from, to) = db.week();
    let dests: Vec<(String, u64)> = db
        .store
        .get_top_destinations(None, db.ws(), Some("r1"), Some(&from), Some(&to), None)
        .await
        .unwrap()
        .into_iter()
        .map(|d| (d.dest, d.total_clicks))
        .collect();
    assert_eq!(dests, vec![("https://a.example".into(), 10), ("https://b.example".into(), 5)]);
}

/// Spec: Statistics filter by workspace, route and period — workspace.
#[tokio::test]
#[ignore]
async fn stats_count_only_the_workspace_asked_for() {
    let db = Db::new();
    let other = format!("{}-other", db.workspace);
    db.clicks(Clicks { n: 7, ..Default::default() }).await;
    db.clicks_in(&other, Clicks { n: 100, ..Default::default() }).await;
    // Outside the period
    db.clicks(Clicks { n: 50, days_ago: 40, ..Default::default() }).await;
    let (from, to) = db.week();
    let daily = db.store.get_daily_stats(None, db.ws(), None, Some(&from), Some(&to)).await.unwrap();
    assert_eq!(daily.iter().map(|d| d.total_clicks).sum::<u64>(), 7);
}

/// Spec: Statistics filter by workspace, route and period — several routes.
#[tokio::test]
#[ignore]
async fn route_performance_returns_each_route_asked_for() {
    let db = Db::new();
    db.clicks(Clicks { n: 3, route: "r1", ..Default::default() }).await;
    db.clicks(Clicks { n: 5, route: "r2", ..Default::default() }).await;
    db.clicks(Clicks { n: 9, route: "r3", ..Default::default() }).await;
    let ids = vec!["r1".to_string(), "r2".to_string()];
    let mut routes: Vec<(String, u64)> = db
        .store
        .get_route_performance(None, db.ws(), Some(&ids), None, None, None)
        .await
        .unwrap()
        .into_iter()
        .map(|r| (r.route_id, r.total_clicks))
        .collect();
    routes.sort();
    assert_eq!(routes, vec![("r1".into(), 3), ("r2".into(), 5)]);
}

/// Spec: Raw clicks are listed newest first.
#[tokio::test]
#[ignore]
async fn raw_clicks_page_newest_first() {
    let db = Db::new();
    // 120 clicks a millisecond apart, in batches of 40 on three days
    for days_ago in [3, 2, 1] {
        db.clicks(Clicks { n: 40, days_ago, ..Default::default() }).await;
    }
    let mut pages = Vec::new();
    for page in 0..3 {
        let mut query = ClickStreamQuery::default();
        query.workspace_id = Some(db.workspace.clone());
        query.limit = Some(50);
        query.offset = Some(page * 50);
        pages.push(db.store.query_clickstream(&query).await.unwrap());
    }
    assert_eq!(pages.iter().map(|p| p.items.len()).collect::<Vec<_>>(), vec![50, 50, 20]);
    let times: Vec<_> = pages.iter().flat_map(|p| p.items.iter().map(|i| i.created)).collect();
    assert!(times.windows(2).all(|w| w[0] >= w[1]), "newest first");
    assert_eq!(times[0].date_naive(), day(1));
    assert_eq!(times[119].date_naive(), day(3));
}

/// Spec: Raw clicks are listed newest first — few recent clicks.
#[tokio::test]
#[ignore]
async fn a_page_reaches_back_past_the_last_days() {
    let db = Db::new();
    // Some within a day, some within a week and some before that
    for (n, days_ago) in [(3, 25), (4, 15), (5, 4), (2, 1)] {
        db.clicks(Clicks { n, days_ago, ..Default::default() }).await;
    }
    let list = |limit, offset| {
        let query = ClickStreamQuery {
            workspace_id: Some(db.workspace.clone()),
            created_from: Some(Utc::now() - Duration::days(20)),
            limit: Some(limit),
            offset: Some(offset),
            ..Default::default()
        };
        let store = &db.store;
        async move { store.query_clickstream(&query).await.unwrap().items.into_iter().map(|i| i.id).collect::<Vec<_>>() }
    };
    // The clicks from 25 days ago are outside the period
    let all = list(100, 0).await;
    assert_eq!(all.len(), 11);
    for (limit, offset) in [(1, 0), (2, 0), (5, 0), (7, 0), (3, 1), (4, 6), (5, 9)] {
        let end = all.len().min((offset + limit) as usize);
        assert_eq!(list(limit, offset).await, all[offset as usize..end], "limit {limit}, offset {offset}");
    }
}

/// Spec: Raw click history is kept for 6 months — clicks within the period.
#[tokio::test]
#[ignore]
async fn clicks_from_five_months_ago_are_listed() {
    let db = Db::new();
    db.clicks(Clicks { n: 2, days_ago: 5 * 31 - 5, ..Default::default() }).await;
    let mut query = ClickStreamQuery::default();
    query.workspace_id = Some(db.workspace.clone());
    assert_eq!(db.store.query_clickstream(&query).await.unwrap().items.len(), 2);
}

/// Spec: Raw click history is kept for 6 months — old totals survive.
#[tokio::test]
#[ignore]
async fn daily_totals_survive_deleting_old_raw_clicks() {
    let db = Db::new();
    let days_ago = 7 * 31;
    db.clicks(Clicks { n: 4, days_ago, ..Default::default() }).await;
    // Apply click_stream's TTL now instead of at the next merge.
    db.run("ALTER TABLE click_stream MATERIALIZE TTL SETTINGS mutations_sync = 1", &[]).await;
    let mut query = ClickStreamQuery::default();
    query.workspace_id = Some(db.workspace.clone());
    assert!(db.store.query_clickstream(&query).await.unwrap().items.is_empty());
    let date = day(days_ago).to_string();
    let daily = db.store.get_daily_stats(None, db.ws(), None, Some(&date), Some(&date)).await.unwrap();
    assert_eq!(daily.iter().map(|d| d.total_clicks).sum::<u64>(), 4);
}

/// Spec: Visitors shown beside clicks — a daily returning visitor.
#[tokio::test]
#[ignore]
async fn summary_counts_a_daily_visitor_once() {
    let db = Db::new();
    for days_ago in 1..=7 {
        db.clicks(Clicks { days_ago, ..Default::default() }).await;
    }
    let (from, to) = db.week();
    let s = db.store.get_summary_stats(None, db.ws(), Some("r1"), Some(&from), Some(&to)).await.unwrap();
    assert_eq!((s.total_clicks, s.visitors, s.bot_clicks, s.human_clicks), (7, 1, 0, 7));

    let empty = db.store.get_summary_stats(None, Some("no-such-workspace"), None, None, None).await.unwrap();
    assert_eq!((empty.total_clicks, empty.visitors), (0, 0));
}

/// Spec: Activity heatmap — time zone.
#[tokio::test]
#[ignore]
async fn activity_is_counted_in_the_requested_time_zone() {
    use chrono::Datelike;
    let db = Db::new();
    db.clicks(Clicks { n: 5, hour: 7, ..Default::default() }).await;
    let (from, to) = db.week();
    let weekday = day(3).weekday().number_from_monday() as u8;
    let cells = |tz: &'static str| {
        let (db, from, to) = (&db, from.clone(), to.clone());
        async move {
            db.store
                .get_activity_stats(None, db.ws(), None, Some(&from), Some(&to), tz)
                .await
                .unwrap()
                .map(|cells| cells.iter().map(|c| (c.weekday, c.hour, c.total_clicks)).collect::<Vec<_>>())
        }
    };
    assert_eq!(cells("UTC").await, Some(vec![(weekday, 7, 5)]));
    // +9, no daylight saving
    assert_eq!(cells("Asia/Tokyo").await, Some(vec![(weekday, 16, 5)]));
    // +5:30: the 07:00 UTC hour starts at 12:30
    assert_eq!(cells("Asia/Kolkata").await, Some(vec![(weekday, 12, 5)]));
    assert_eq!(cells("Nowhere/Fake").await, None);
}

/// Spec: Clicks by source — two sources; Source data begins at its launch.
#[tokio::test]
#[ignore]
async fn sources_split_recorded_clicks_and_count_older_ones_as_not_recorded() {
    let db = Db::new();
    db.clicks(Clicks { n: 70, referrer: "news.example.com", in_app: "", ..Default::default() }).await;
    db.clicks(Clicks { n: 30, referrer: "", in_app: "", ..Default::default() }).await;
    // An in-app browser wins over its referrer
    db.clicks(Clicks { n: 5, referrer: "l.instagram.com", in_app: "instagram", ..Default::default() }).await;
    // Made before sources were recorded
    db.clicks(Clicks { n: 40, days_ago: 6, ..Default::default() }).await;
    let (from, to) = db.week();

    let read = || db.store.get_sources_stats(None, db.ws(), None, Some(&from), Some(&to), None);
    let before = read().await.unwrap();
    db.merge().await;
    let after = read().await.unwrap();
    for s in [before, after] {
        let rows: Vec<_> = s.sources.iter().map(|r| (r.source.as_str(), r.total_clicks)).collect();
        assert_eq!(rows, [("news.example.com", 70), ("_direct", 30), ("app:instagram", 5)]);
        assert_eq!((s.recorded_clicks, s.not_recorded), (105, 40));
        assert!(s.recorded_since.is_some());
    }

    let top = db.store.get_sources_stats(None, db.ws(), None, Some(&from), Some(&to), Some(1)).await.unwrap();
    assert_eq!(top.sources.len(), 1);
    assert_eq!(top.recorded_clicks, 105, "the total covers the sources not listed");
}

/// Spec: Clicks by variant — uneven split; Variant data begins at its launch.
#[tokio::test]
#[ignore]
async fn variants_split_a_route_and_keep_plain_and_older_clicks_apart() {
    let db = Db::new();
    db.clicks(Clicks { n: 600, variant: "cond-0", ..Default::default() }).await;
    db.clicks(Clicks { n: 400, variant: "_default", ..Default::default() }).await;
    // Before the route had rules, and before variants were recorded
    db.clicks(Clicks { n: 50, variant: "", days_ago: 5, ..Default::default() }).await;
    db.clicks(Clicks { n: 20, days_ago: 6, ..Default::default() }).await;
    let (from, to) = db.week();

    let v = db.store.get_variants_stats(None, db.ws(), Some("r1"), Some(&from), Some(&to)).await.unwrap();
    let rows: Vec<_> = v.variants.iter().map(|r| (r.variant.as_str(), r.total_clicks)).collect();
    assert_eq!(rows, [("cond-0", 600), ("_default", 400)]);
    assert_eq!((v.no_variant, v.not_recorded), (50, 20));
    assert!(v.recorded_since.is_some());
}
