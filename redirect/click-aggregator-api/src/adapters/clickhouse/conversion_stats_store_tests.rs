//! Needs ClickHouse with the migrations applied:
//! `CONVERSIONS_CLICKHOUSE_URL`, `_USER`, `_PASSWORD` and `_DATABASE`.
//! Run with `cargo test -p click-aggregator-api -- --ignored`.
//!
//! Each test writes to a workspace of its own.

use chrono::{DateTime, Duration, NaiveDate, TimeZone, Utc};
use serde_json::{json, Value};

use super::conversion_stats_store::{ConversionStatsStore, Dim, Segment, StatsRequest};

struct Db {
    store: ConversionStatsStore,
    http: reqwest::Client,
    url: String,
    user: String,
    password: String,
    database: String,
    workspace: String,
    conversion: String,
    seq: std::sync::atomic::AtomicU64,
}

fn at(s: &str) -> DateTime<Utc> {
    let s = if s.len() == 10 { format!("{s} 12:00") } else { s.to_string() };
    Utc.from_utc_datetime(&chrono::NaiveDateTime::parse_from_str(&s, "%Y-%m-%d %H:%M").unwrap())
}

fn day(s: &str) -> NaiveDate {
    s.parse().unwrap()
}

fn ts(t: DateTime<Utc>) -> String {
    t.format("%Y-%m-%d %H:%M:%S%.3f").to_string()
}

/// A click for events: its ID, time, route and country.
#[derive(Clone)]
struct Click {
    id: String,
    at: DateTime<Utc>,
    route: String,
    country: String,
}

impl Db {
    fn new() -> Self {
        let var = |name: &str| std::env::var(format!("CONVERSIONS_CLICKHOUSE_{name}")).unwrap();
        let (url, user, password, database) = (var("URL"), var("USER"), var("PASSWORD"), var("DATABASE"));
        Self {
            store: ConversionStatsStore::new(&url, &user, &password, &database),
            http: reqwest::Client::new(),
            url,
            user,
            password,
            database,
            workspace: format!("stats-test-{}", rand::random::<u64>()),
            conversion: format!("conv-{}", rand::random::<u64>()),
            seq: Default::default(),
        }
    }

    fn next(&self) -> u64 {
        self.seq.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    }

    async fn insert(&self, table: &str, rows: &[Value]) {
        let body: String = rows.iter().map(|r| format!("{r}\n")).collect();
        let response = self
            .http
            .post(&self.url)
            .query(&[
                ("user", self.user.as_str()),
                ("password", &self.password),
                ("database", &self.database),
                ("query", &format!("INSERT INTO {table} FORMAT JSONEachRow")),
            ])
            .body(body)
            .send()
            .await
            .unwrap();
        let status = response.status();
        assert!(status.is_success(), "{}", response.text().await.unwrap());
    }

    /// A trackable click, counted in the daily clicks view.
    async fn click(&self, at: DateTime<Utc>, route: &str, country: &str) -> Click {
        self.clicks(1, at, route, country).await.remove(0)
    }

    /// Trackable clicks, inserted at once.
    async fn clicks(&self, n: usize, at: DateTime<Utc>, route: &str, country: &str) -> Vec<Click> {
        let clicks: Vec<Click> = (0..n)
            .map(|_| Click { id: format!("click-{}", self.next()), at, route: route.into(), country: country.into() })
            .collect();
        let rows: Vec<Value> = clicks
            .iter()
            .map(|c| {
                json!({
                    "id": c.id, "owner_id": self.workspace, "workspace_id": self.workspace,
                    "route_id": route, "created": ts(at), "country": country,
                    "device_family": "Mac", "os_family": "Mac OS X", "user_agent_family": "Safari",
                    "is_trackable": 1,
                })
            })
            .collect();
        self.insert("click_stream", &rows).await;
        clicks
    }

    fn row(&self, step: &str, is_final: bool, value: Option<&str>, currency: &str, occurred: DateTime<Utc>) -> Value {
        let n = self.next();
        json!({
            "workspace_id": self.workspace, "conversion_id": self.conversion,
            "dedupe_key": format!("k{n}"), "version": 1, "id": format!("e{n}"),
            "kind": "event", "status": "unattributed", "reason": "no_click_id", "source": "server",
            "test": 0, "step": step, "step_order": 0, "is_final": is_final as u8,
            "event_id": format!("ev{n}"), "external_id": format!("x{n}"), "refund_id": "",
            "click_id": "", "value": value, "currency": currency,
            "occurred_at": ts(occurred), "received_at": ts(occurred),
            "click_at": "1970-01-01 00:00:00.000", "route_id": "", "country": "",
            "device_family": "", "os_family": "", "user_agent_family": "",
        })
    }

    fn attributed(&self, mut row: Value, click: &Click) -> Value {
        let r = row.as_object_mut().unwrap();
        r.insert("status".into(), "attributed".into());
        r.insert("reason".into(), "".into());
        r.insert("click_id".into(), click.id.clone().into());
        r.insert("click_at".into(), ts(click.at).into());
        r.insert("route_id".into(), click.route.clone().into());
        r.insert("country".into(), click.country.clone().into());
        r.insert("device_family".into(), "Mac".into());
        r.insert("os_family".into(), "Mac OS X".into());
        r.insert("user_agent_family".into(), "Safari".into());
        row
    }

    /// A step event of a click. Returns its external ID.
    async fn step(&self, click: &Click, step: &str, is_final: bool, value: Option<&str>, occurred: DateTime<Utc>) -> String {
        let row = self.attributed(self.row(step, is_final, value, "EUR", occurred), click);
        let external_id = row["external_id"].as_str().unwrap().to_string();
        self.insert("conversion_events", &[row]).await;
        external_id
    }

    async fn purchase(&self, click: &Click, value: &str, occurred: DateTime<Utc>) -> String {
        self.step(click, "purchase", true, Some(value), occurred).await
    }

    /// Clicks that each convert `after` the click, inserted at once.
    async fn purchases(&self, n: usize, at: DateTime<Utc>, after: Duration) {
        let clicks = self.clicks(n, at, "r1", "DE").await;
        let rows: Vec<Value> = clicks
            .iter()
            .map(|c| self.attributed(self.row("purchase", true, Some("1"), "EUR", at + after), c))
            .collect();
        self.insert("conversion_events", &rows).await;
    }

    async fn unattributed(&self, value: &str, currency: &str, occurred: DateTime<Utc>) -> String {
        let row = self.row("purchase", true, Some(value), currency, occurred);
        let external_id = row["external_id"].as_str().unwrap().to_string();
        self.insert("conversion_events", &[row]).await;
        external_id
    }

    async fn refund(&self, external_id: &str, value: &str, currency: &str, occurred: DateTime<Utc>) {
        let mut row = self.row("", true, Some(value), currency, occurred);
        let r = row.as_object_mut().unwrap();
        r.insert("kind".into(), "refund".into());
        r.insert("external_id".into(), external_id.into());
        r.insert("refund_id".into(), format!("r{}", self.next()).into());
        self.insert("conversion_events", &[row]).await;
    }

    fn request(&self, from: &str, to: &str) -> StatsRequest {
        StatsRequest {
            from: day(from),
            to: day(to),
            routes: vec![],
            window_days: 30,
            steps: vec!["view".into(), "cart".into(), "purchase".into()],
            segment: Segment::default(),
            now: Some(at("2026-06-30")),
        }
    }
}

fn eur(f: &super::conversion_stats_store::Figures) -> String {
    f.currencies
        .iter()
        .find(|c| c.currency == "EUR")
        .map_or("none".into(), |c| c.net_revenue.normalize().to_string())
}

#[tokio::test]
#[ignore]
async fn empty_period() {
    let db = Db::new();
    let s = db.store.summary(&db.workspace, &db.conversion, &db.request("2026-03-01", "2026-03-30")).await.unwrap();
    assert_eq!(s.current.conversions, 0);
    assert_eq!(s.current.clicks, 0);
    assert_eq!(s.current.rate, None, "no clicks: unavailable, not zero");
    assert!(s.current.currencies.is_empty());
    assert_eq!(s.current.unattributed, Some(0));
    assert_eq!(s.previous.conversions, 0);

    let t = db.store.timeseries(&db.workspace, &db.conversion, &db.request("2026-03-01", "2026-03-03")).await.unwrap();
    assert_eq!(t.days.len(), 3, "days without data are zero, not missing");
    assert!(t.days.iter().all(|d| d.conversions == 0 && d.rate.is_none()));
}

#[tokio::test]
#[ignore]
async fn key_figures_and_previous_period() {
    let db = Db::new();
    let clicks = db.clicks(4, at("2026-03-10"), "r1", "DE").await;
    db.purchase(&clicks[0], "40", at("2026-03-10 13:00")).await;
    db.purchase(&clicks[1], "20", at("2026-03-11")).await;
    // Repeat purchase: counts as a conversion, once in the rate.
    db.purchase(&clicks[1], "30", at("2026-03-12")).await;
    let earlier = db.click(at("2026-02-10"), "r1", "DE").await;
    db.purchase(&earlier, "10", at("2026-02-10 13:00")).await;
    // Excluded: a test event and a rejected one.
    let mut test = db.attributed(db.row("purchase", true, Some("999"), "EUR", at("2026-03-10")), &clicks[2]);
    test["test"] = 1.into();
    db.insert("conversion_events", &[test]).await;
    db.insert(
        "conversion_rejected",
        &[json!({"workspace_id": db.workspace, "conversion_id": db.conversion, "id": "rej",
                 "reason": "origin_not_allowed", "kind": "event", "step": "purchase", "value": "999",
                 "currency": "EUR", "occurred_at": ts(at("2026-03-10")), "received_at": ts(at("2026-03-10"))})],
    )
    .await;

    let s = db.store.summary(&db.workspace, &db.conversion, &db.request("2026-03-01", "2026-03-30")).await.unwrap();
    let c = &s.current;
    assert_eq!((c.conversions, c.clicks, c.converting_clicks), (3, 4, 2));
    assert_eq!(c.rate, Some(0.5));
    assert_eq!(eur(c), "90");
    let e = &c.currencies[0];
    assert_eq!(e.average_value.unwrap().normalize().to_string(), "30");
    assert_eq!(e.revenue_per_click.unwrap().normalize().to_string(), "22.5");
    assert_eq!((s.previous.conversions, s.previous.clicks), (1, 1));
    assert_eq!(eur(&s.previous), "10");
}

#[tokio::test]
#[ignore]
async fn currencies_are_not_added() {
    let db = Db::new();
    db.unattributed("10", "EUR", at("2026-03-05")).await;
    db.unattributed("7", "USD", at("2026-03-05")).await;
    let s = db.store.summary(&db.workspace, &db.conversion, &db.request("2026-03-01", "2026-03-30")).await.unwrap();
    let got: Vec<_> = s
        .current
        .currencies
        .iter()
        .map(|c| (c.currency.as_str(), c.conversions, c.net_revenue.normalize().to_string()))
        .collect();
    assert_eq!(got, [("EUR", 1, "10".into()), ("USD", 1, "7".into())]);
    let t = db.store.timeseries(&db.workspace, &db.conversion, &db.request("2026-03-05", "2026-03-05")).await.unwrap();
    assert_eq!(t.days[0].revenue.len(), 2);
}

/// Spec: Conversions by variant — comparing variants.
#[tokio::test]
#[ignore]
async fn variants_get_their_own_rate_and_revenue() {
    let db = Db::new();
    let when = at("2026-03-03");
    let mut refunded = None;
    for (variant, converting) in [("cond-0", 25), ("_default", 40)] {
        let ids: Vec<String> = (0..500).map(|_| format!("click-{}", db.next())).collect();
        let rows: Vec<Value> = ids
            .iter()
            .map(|id| {
                json!({
                    "id": id, "owner_id": db.workspace, "workspace_id": db.workspace,
                    "route_id": "r1", "created": ts(when), "country": "DE",
                    "device_family": "Mac", "os_family": "Mac OS X", "user_agent_family": "Safari",
                    "is_trackable": 1, "variant": variant,
                })
            })
            .collect();
        db.insert("click_stream", &rows).await;
        let events: Vec<Value> = ids[..converting]
            .iter()
            .map(|id| {
                let click = Click { id: id.clone(), at: when, route: "r1".into(), country: "DE".into() };
                let row = db.row("purchase", true, Some("10"), "EUR", when + Duration::hours(1));
                let mut row = db.attributed(row, &click);
                row.as_object_mut().unwrap().insert("variant".into(), variant.into());
                row
            })
            .collect();
        if variant == "cond-0" {
            refunded = Some(events[0]["external_id"].as_str().unwrap().to_string());
        }
        db.insert("conversion_events", &events).await;
    }
    db.refund(&refunded.unwrap(), "10", "EUR", at("2026-03-20")).await;

    let q = db.request("2026-03-01", "2026-03-31");
    let rows = db.store.breakdown(&db.workspace, &db.conversion, &q, Dim::Variant).await.unwrap();
    let got: Vec<_> = rows
        .iter()
        .map(|r| (r.key.as_str(), r.clicks, r.conversions, r.rate, r.revenue["EUR"].as_str()))
        .collect();
    assert_eq!(
        got,
        [("_default", Some(500), 40, Some(0.08), "400"), ("cond-0", Some(500), 25, Some(0.05), "240")]
    );

    // The variant table cannot be cut by country: no clicks, so no rate.
    let mut by_country = q;
    by_country.segment.country = Some("DE".into());
    let rows = db.store.breakdown(&db.workspace, &db.conversion, &by_country, Dim::Variant).await.unwrap();
    assert!(rows.iter().all(|r| r.clicks.is_none() && r.rate.is_none()));
    assert_eq!(rows.iter().map(|r| r.conversions).sum::<u64>(), 65);
}

#[tokio::test]
#[ignore]
async fn refunds_fall_on_the_original_date() {
    let db = Db::new();
    let click = db.click(at("2026-03-03"), "r1", "DE").await;
    let purchase = db.purchase(&click, "49", at("2026-03-03 13:00")).await;
    db.refund(&purchase, "20", "EUR", at("2026-04-10")).await;
    // Unattributed original: total revenue only.
    let other = db.unattributed("15", "EUR", at("2026-03-04")).await;
    db.refund(&other, "5", "EUR", at("2026-04-11")).await;
    // Excess refund: no more than the original.
    db.refund(&purchase, "100", "EUR", at("2026-04-12")).await;

    let march = db.store.summary(&db.workspace, &db.conversion, &db.request("2026-03-01", "2026-03-31")).await.unwrap();
    // Attributed: 49 - 20 - 29 (the excess refund, capped). Unattributed: 15 - 5.
    assert_eq!(eur(&march.current), "10");
    let april = db.store.summary(&db.workspace, &db.conversion, &db.request("2026-04-01", "2026-04-30")).await.unwrap();
    assert_eq!(eur(&april.current), "none", "April is unchanged");

    let routes = db
        .store
        .breakdown(&db.workspace, &db.conversion, &db.request("2026-03-01", "2026-03-31"), Dim::Route)
        .await
        .unwrap();
    assert_eq!(routes.len(), 1);
    assert_eq!(routes[0].revenue["EUR"], "0", "only the attributed refund reduces the route");
}

#[tokio::test]
#[ignore]
async fn late_conversion_counts_on_click_date() {
    let db = Db::new();
    let monday = db.click(at("2026-03-02"), "r1", "DE").await;
    db.clicks(3, at("2026-03-02"), "r1", "DE").await;
    db.purchase(&monday, "10", at("2026-03-06")).await;
    let t = db.store.timeseries(&db.workspace, &db.conversion, &db.request("2026-03-02", "2026-03-06")).await.unwrap();
    let mon = &t.days[0];
    assert_eq!((mon.clicks, mon.converting_clicks, mon.rate), (4, 1, Some(0.25)));
    assert_eq!(mon.conversions, 0, "the conversion itself is on its own date");
    assert_eq!(t.days[4].conversions, 1);
    assert_eq!(t.days[4].rate, None);
}

#[tokio::test]
#[ignore]
async fn unattributed_events() {
    let db = Db::new();
    let click = db.click(at("2026-03-02"), "r1", "DE").await;
    db.purchase(&click, "10", at("2026-03-02 13:00")).await;
    db.unattributed("10", "EUR", at("2026-03-02")).await;
    let q = db.request("2026-03-01", "2026-03-31");
    let s = db.store.summary(&db.workspace, &db.conversion, &q).await.unwrap();
    assert_eq!((s.current.conversions, s.current.converting_clicks), (2, 1));
    assert_eq!(s.current.unattributed, Some(1));
    for dim in [Dim::Route, Dim::Country, Dim::Device, Dim::Browser, Dim::Source] {
        let rows = db.store.breakdown(&db.workspace, &db.conversion, &q, dim).await.unwrap();
        assert_eq!(rows.iter().map(|r| r.conversions).sum::<u64>(), 1, "{dim:?}");
        assert!(rows.iter().all(|r| !r.key.is_empty()), "{dim:?}");
    }
    let funnel = db.store.funnel(&db.workspace, &db.conversion, &q).await.unwrap();
    assert_eq!(funnel.stages.last().unwrap().clicks, 1);

    let mut q = q;
    q.segment.country = Some("DE".into());
    let s = db.store.summary(&db.workspace, &db.conversion, &q).await.unwrap();
    assert_eq!(s.current.unattributed, None, "hidden under a filter");
    assert_eq!(s.current.conversions, 1);
}

#[tokio::test]
#[ignore]
async fn segments_filter_clicks_and_conversions() {
    let db = Db::new();
    let de = db.clicks(4, at("2026-03-02"), "r1", "DE").await;
    let fr = db.clicks(2, at("2026-03-02"), "r2", "FR").await;
    db.purchase(&de[0], "10", at("2026-03-02 13:00")).await;
    db.purchase(&fr[0], "30", at("2026-03-02 13:00")).await;
    db.purchase(&fr[1], "30", at("2026-03-02 13:00")).await;

    let mut q = db.request("2026-03-01", "2026-03-31");
    q.segment.country = Some("DE".into());
    let s = db.store.summary(&db.workspace, &db.conversion, &q).await.unwrap();
    assert_eq!((s.current.clicks, s.current.converting_clicks, s.current.conversions), (4, 1, 1));
    assert_eq!(eur(&s.current), "10");
    let f = db.store.funnel(&db.workspace, &db.conversion, &q).await.unwrap();
    assert_eq!(f.stages[0].clicks, 4);

    // Coverage narrowed to r2: applies to the whole period.
    let mut q = db.request("2026-03-01", "2026-03-31");
    q.routes = vec!["r2".into()];
    let s = db.store.summary(&db.workspace, &db.conversion, &q).await.unwrap();
    assert_eq!((s.current.clicks, s.current.converting_clicks), (2, 2));
    assert_eq!(s.current.rate, Some(1.0));
}

#[tokio::test]
#[ignore]
async fn funnel_from_clicks() {
    let db = Db::new();
    let c = db.clicks(10, at("2026-03-02 10:00"), "r1", "DE").await;
    let t0 = at("2026-03-02 10:00");
    // Five clicks go view -> cart -> purchase: view after 10 min, cart 1 h
    // after view (2 h for one), purchase 1 h after cart.
    for (n, click) in c[..5].iter().enumerate() {
        db.step(click, "view", false, None, t0 + Duration::minutes(10)).await;
        let cart = t0 + Duration::minutes(10) + Duration::hours(if n == 0 { 2 } else { 1 });
        db.step(click, "cart", false, None, cart).await;
        // Repeat cart event: the first is used.
        db.step(click, "cart", false, None, cart + Duration::hours(5)).await;
        db.purchase(click, "10", cart + Duration::hours(1)).await;
    }
    // One click skips cart; one fires only the purchase.
    db.step(&c[5], "view", false, None, t0 + Duration::minutes(10)).await;
    db.purchase(&c[5], "10", t0 + Duration::hours(3)).await;
    db.purchase(&c[6], "10", t0 + Duration::hours(3)).await;
    // One stops at view.
    db.step(&c[7], "view", false, None, t0 + Duration::minutes(10)).await;

    let f = db.store.funnel(&db.workspace, &db.conversion, &db.request("2026-03-01", "2026-03-31")).await.unwrap();
    let got: Vec<_> = f.stages.iter().map(|s| (s.step.as_str(), s.clicks, s.observed)).collect();
    assert_eq!(got, [("", 10, 10), ("view", 8, 7), ("cart", 7, 5), ("purchase", 7, 7)]);
    assert_eq!(f.stages[1].completion, Some(0.8));
    assert_eq!(f.stages[2].completion, Some(7.0 / 8.0));

    // view: the 7 clicks that fired it, 10 min after the click each.
    assert_eq!((f.stages[1].timed_clicks, f.stages[1].median_ms), (7, Some(600_000)));
    // cart: the 5 observed at view and cart; inferred clicks are left out.
    assert_eq!((f.stages[2].timed_clicks, f.stages[2].median_ms), (5, Some(3_600_000)));
    // purchase: the 5 observed at cart; c[5] skipped cart, c[6] skipped all.
    assert_eq!((f.stages[3].timed_clicks, f.stages[3].median_ms), (5, Some(3_600_000)));

    let b = db.store.time_to_convert(&db.workspace, &db.conversion, &db.request("2026-03-01", "2026-03-31")).await.unwrap();
    let got: Vec<_> = b.iter().map(|b| (b.bucket.as_str(), b.clicks)).collect();
    assert_eq!(got, [("<1h", 0), ("1-24h", 7), ("1-3d", 0), ("3-7d", 0), ("7d+", 0)]);
}

#[tokio::test]
#[ignore]
async fn too_few_timed_clicks_give_no_median() {
    let db = Db::new();
    let c = db.click(at("2026-03-02 10:00"), "r1", "DE").await;
    db.step(&c, "view", false, None, at("2026-03-02 10:10")).await;
    let f = db.store.funnel(&db.workspace, &db.conversion, &db.request("2026-03-01", "2026-03-31")).await.unwrap();
    assert_eq!((f.stages[1].timed_clicks, f.stages[1].median_ms), (1, None));
}

#[tokio::test]
#[ignore]
async fn incomplete_dates() {
    let now = at("2026-06-30");

    // Too little history: the window.
    let db = Db::new();
    let q = db.request("2026-06-01", "2026-06-30");
    let s = db.store.summary(&db.workspace, &db.conversion, &q).await.unwrap();
    assert_eq!(s.incomplete_from, (now - Duration::days(30)).date_naive());

    // Fast converters: the 72-hour minimum.
    let db = Db::new();
    db.purchases(50, now - Duration::days(10), Duration::hours(2)).await;
    let s = db.store.summary(&db.workspace, &db.conversion, &q).await.unwrap();
    assert_eq!(s.incomplete_from, (now - Duration::hours(72)).date_naive());
    let t = db.store.timeseries(&db.workspace, &db.conversion, &q).await.unwrap();
    assert!(t.days.iter().filter(|d| d.incomplete).all(|d| d.date >= s.incomplete_from));
    assert_eq!(t.days.iter().filter(|d| d.incomplete).count(), 4);

    // Slow converters: the measured lag.
    let db = Db::new();
    db.purchases(50, now - Duration::days(20), Duration::days(10)).await;
    let s = db.store.summary(&db.workspace, &db.conversion, &q).await.unwrap();
    assert_eq!(s.incomplete_from, (now - Duration::days(10)).date_naive());
}

/// Seeds one workspace with 1,000,000 trackable clicks over 90 days on 50
/// routes, 50,000 converting clicks with view, cart and purchase events, and
/// 2,000 refunds; then times each query. Writes a lot, so it runs only with
/// `CONVERSION_STATS_MEASURE=1`:
///
/// `CONVERSION_STATS_MEASURE=1 cargo test -p click-aggregator-api measure -- --ignored --nocapture`
#[tokio::test]
#[ignore]
async fn measure_on_seeded_data() {
    if std::env::var("CONVERSION_STATS_MEASURE").as_deref() != Ok("1") {
        return;
    }
    let db = Db::new();
    let sql = |q: String| {
        let db = &db;
        async move {
            let r = db
                .http
                .post(&db.url)
                .query(&[("user", db.user.as_str()), ("password", &db.password), ("database", &db.database)])
                .body(q)
                .send()
                .await
                .unwrap();
            let status = r.status();
            assert!(status.is_success(), "{}", r.text().await.unwrap());
        }
    };
    let (w, c) = (&db.workspace, &db.conversion);
    let start = "toDateTime64('2026-04-01 00:00:00', 3, 'UTC')";
    sql(format!(
        "INSERT INTO click_stream (id, owner_id, workspace_id, route_id, created, country, device_family, \
         os_family, user_agent_family, is_trackable) \
         SELECT concat('pc', toString(number)), '{w}', '{w}', concat('r', toString(number % 50)), \
             {start} + toIntervalSecond(number * 7 % 7776000), concat('C', toString(number % 20)), \
             'Mac', 'Mac OS X', 'Safari', 1 FROM numbers(1000000)"
    ))
    .await;
    // Every 20th click converts: view after 10 min, cart after 1 h, purchase after 1 day.
    for (step, is_final, after, value) in [("view", 0, 600, "NULL"), ("cart", 0, 3600, "NULL"), ("purchase", 1, 86400, "toDecimal64(49, 4)")] {
        sql(format!(
            "INSERT INTO conversion_events (workspace_id, conversion_id, dedupe_key, version, id, kind, status, \
             source, test, step, is_final, external_id, click_id, value, currency, occurred_at, received_at, \
             click_at, route_id, country, device_family, os_family, user_agent_family) \
             SELECT '{w}', '{c}', concat('{step}', toString(n)), 1, concat('{step}', toString(n)), 'event', \
                 'attributed', 'server', 0, '{step}', {is_final}, concat('x', toString(n)), concat('pc', toString(n)), \
                 {value}, 'EUR', t + toIntervalSecond({after}), t + toIntervalSecond({after}), t, \
                 concat('r', toString(n % 50)), concat('C', toString(n % 20)), 'Mac', 'Mac OS X', 'Safari' \
             FROM (SELECT number * 20 AS n, {start} + toIntervalSecond(n * 7 % 7776000) AS t FROM numbers(50000))"
        ))
        .await;
    }
    sql(format!(
        "INSERT INTO conversion_events (workspace_id, conversion_id, dedupe_key, version, id, kind, status, source, \
         test, is_final, external_id, refund_id, value, currency, occurred_at, received_at) \
         SELECT '{w}', '{c}', concat('rf', toString(number)), 1, concat('rf', toString(number)), 'refund', \
             'unattributed', 'server', 0, 1, concat('x', toString(number * 500)), concat('rf', toString(number)), \
             toDecimal64(10, 4), 'EUR', {start} + toIntervalDay(80), {start} + toIntervalDay(80) FROM numbers(2000)"
    ))
    .await;

    let mut q = db.request("2026-05-01", "2026-05-30");
    q.now = Some(at("2026-06-30"));
    let mut long = db.request("2026-04-01", "2026-06-29");
    long.now = q.now;
    let mut seg = q.clone();
    seg.segment.country = Some("C3".into());
    let (s, wid, cid) = (&db.store, w.as_str(), c.as_str());
    macro_rules! time {
        ($name:expr, $e:expr) => {{
            let t = std::time::Instant::now();
            let _ = $e.await.unwrap();
            println!("{:<34} {:>6} ms", $name, t.elapsed().as_millis());
        }};
    }
    // Twice each: the first run reads from S3, the second from cache.
    for round in ["cold", "warm"] {
        println!("-- {round}");
        time!("summary 30d", s.summary(wid, cid, &q));
        time!("summary 30d, country filter", s.summary(wid, cid, &seg));
        time!("timeseries 30d", s.timeseries(wid, cid, &q));
        time!("timeseries 90d", s.timeseries(wid, cid, &long));
        time!("funnel 30d", s.funnel(wid, cid, &q));
        time!("funnel 90d", s.funnel(wid, cid, &long));
        time!("time to convert 30d", s.time_to_convert(wid, cid, &q));
        time!("routes 30d", s.breakdown(wid, cid, &q, Dim::Route));
        time!("countries 30d", s.breakdown(wid, cid, &q, Dim::Country));
        time!("sources 30d", s.breakdown(wid, cid, &q, Dim::Source));
    }
}
