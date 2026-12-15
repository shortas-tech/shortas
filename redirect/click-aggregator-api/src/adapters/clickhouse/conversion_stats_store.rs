//! Conversion statistics.
//!
//! Every figure is built from four queries, each grouped by one [`Dim`]:
//!
//! - totals: final-step events by event date, attributed and (when no segment
//!   filter is set) unattributed, with refunds on the refunded event's date;
//! - cohort: attributed final-step events by click date;
//! - cohort revenue: the same, per currency, with refunds on the refunded
//!   event's click date;
//! - clicks: trackable clicks on covered routes.
//!
//! Test events are left out everywhere; rejected events are in another table.

use std::collections::{BTreeMap, HashMap};

use anyhow::{bail, ensure, Result};
use chrono::{DateTime, Duration, NaiveDate, Utc};
use rust_decimal::Decimal;
use serde::{de::DeserializeOwned, Deserialize, Serialize};

/// Longest period, in days.
pub const MAX_DAYS: i64 = 366;
/// Attributed figures can change this long after an event is received.
pub const LATE_HORIZON_HOURS: i64 = 72;
/// History used to measure the time to convert.
pub const LAG_SAMPLE_DAYS: i64 = 90;
/// Fewer attributed conversions than this and the window is used instead.
pub const LAG_MIN_EVENTS: u64 = 50;
/// Fewer timed clicks than this and no median is given.
pub const MIN_TIMED_CLICKS: u64 = 5;

/// Optional filters that apply to clicks and conversions alike.
#[derive(Debug, Clone, Default, Serialize, Deserialize, salvo::oapi::ToSchema)]
pub struct Segment {
    pub route_id: Option<String>,
    pub country: Option<String>,
    pub device: Option<String>,
    pub browser: Option<String>,
}

impl Segment {
    pub fn is_set(&self) -> bool {
        [&self.route_id, &self.country, &self.device, &self.browser]
            .iter()
            .any(|f| f.as_deref().is_some_and(|v| !v.is_empty()))
    }
}

/// What a statistics request needs to know about the conversion.
#[derive(Debug, Clone, Deserialize, salvo::oapi::ToSchema)]
pub struct StatsRequest {
    /// First day, UTC (YYYY-MM-DD).
    pub from: NaiveDate,
    /// Last day, inclusive.
    pub to: NaiveDate,
    /// Covered routes; empty when the conversion covers every route.
    #[serde(default)]
    pub routes: Vec<String>,
    /// Attribution window in days.
    pub window_days: u32,
    /// Active step keys, in order.
    #[serde(default)]
    pub steps: Vec<String>,
    #[serde(default)]
    pub segment: Segment,
    /// For tests; the current time otherwise.
    #[serde(skip)]
    pub now: Option<DateTime<Utc>>,
}

impl StatsRequest {
    pub fn validate(&self) -> Result<()> {
        ensure!(self.from <= self.to, "from is after to");
        ensure!(self.days() <= MAX_DAYS, "the period is longer than {MAX_DAYS} days");
        ensure!((1..=90).contains(&self.window_days), "windowDays must be 1 to 90");
        Ok(())
    }

    fn days(&self) -> i64 {
        (self.to - self.from).num_days() + 1
    }

    fn now(&self) -> DateTime<Utc> {
        self.now.unwrap_or_else(Utc::now)
    }

    /// The period of equal length just before this one.
    fn previous(&self) -> (NaiveDate, NaiveDate) {
        let to = self.from - Duration::days(1);
        (to - Duration::days(self.days() - 1), to)
    }

    fn dates(&self) -> impl Iterator<Item = NaiveDate> + '_ {
        self.from.iter_days().take_while(|d| *d <= self.to)
    }
}

/// How rows are grouped. Each variant is one fixed set of SQL expressions,
/// so nothing a caller sends ends up in the SQL text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dim {
    None,
    Route,
    Country,
    Device,
    Browser,
    Source,
    /// The conditional rule that served the click; see `variant_clicks_sql`
    Variant,
    EventDate,
    ClickDate,
}

impl Dim {
    /// On `conversion_events`.
    fn event(self) -> &'static str {
        match self {
            Dim::None => "''",
            Dim::Route => "route_id",
            Dim::Country => "country",
            Dim::Device => "device_family",
            Dim::Browser => "user_agent_family",
            Dim::Source => "toString(source)",
            Dim::Variant => "variant",
            Dim::EventDate => "toString(toDate(occurred_at))",
            Dim::ClickDate => "toString(toDate(click_at))",
        }
    }

    /// On `conversion_refunds`, for the refunded event.
    fn refund(self) -> &'static str {
        match self {
            Dim::None => "''",
            Dim::Route => "original_route_id",
            Dim::Country => "original_country",
            Dim::Device => "original_device_family",
            Dim::Browser => "original_user_agent_family",
            Dim::Source => "toString(original_source)",
            Dim::Variant => "original_variant",
            Dim::EventDate => "toString(toDate(original_occurred_at))",
            Dim::ClickDate => "toString(toDate(original_click_at))",
        }
    }

    /// On `trackable_clicks_daily`; `None` when clicks have no such value.
    /// Variants are on a table of their own: see `variant_clicks_sql`.
    fn clicks(self) -> Option<&'static str> {
        Some(match self {
            Dim::None => "''",
            Dim::Route => "route_id",
            Dim::Country => "country",
            Dim::Device => "device_family",
            Dim::Browser => "user_agent_family",
            Dim::ClickDate => "toString(date)",
            Dim::Source | Dim::Variant | Dim::EventDate => return None,
        })
    }
}

// ============================================================================
// SQL
// ============================================================================

const EVENTS: &str = "conversion_events FINAL WHERE workspace_id = {workspace_id:String} \
    AND conversion_id = {conversion_id:String} AND kind = 'event' AND test = 0";

const REFUNDS: &str = "conversion_refunds(workspace_id = {workspace_id:String}, \
    conversion_id = {conversion_id:String}) WHERE test = 0 AND applied > 0";

/// Covered routes and the segment, on columns with the given prefix.
fn segment(prefix: &str) -> String {
    format!(
        "(empty({{routes:Array(String)}}) OR has({{routes:Array(String)}}, {p}route_id)) \
         AND ({{route:String}} = '' OR {p}route_id = {{route:String}}) \
         AND ({{country:String}} = '' OR {p}country = {{country:String}}) \
         AND ({{device:String}} = '' OR {p}device_family = {{device:String}}) \
         AND ({{browser:String}} = '' OR {p}user_agent_family = {{browser:String}})",
        p = prefix
    )
}

/// Attributed rows in the segment, or unattributed rows when no segment
/// filter is set (they have no click to filter on).
fn attributed_or_whole(prefix: &str) -> String {
    format!(
        "({p}status = 'attributed' AND {seg} OR {p}status = 'unattributed' AND {{segmented:UInt8}} = 0)",
        p = prefix,
        seg = segment(prefix)
    )
}

const PERIOD_EVENT: &str = "toDate(occurred_at) BETWEEN {from:Date} AND {to:Date}";
const PERIOD_CLICK: &str = "toDate(click_at) BETWEEN {from:Date} AND {to:Date}";

fn totals_sql(dim: Dim) -> String {
    format!(
        "SELECT key, currency, sum(conversions) AS conversions, \
             toString(sum(gross)) AS gross, toString(sum(refunded)) AS refunded
         FROM (
             SELECT {ek} AS key, toString(currency) AS currency, count() AS conversions,
                 sum(toDecimal128(ifNull(value, 0), 4)) AS gross, toDecimal128(0, 4) AS refunded
             FROM {EVENTS} AND is_final = 1 AND {PERIOD_EVENT} AND {ev}
             GROUP BY key, currency
             UNION ALL
             SELECT {rk}, toString(currency), 0, toDecimal128(0, 4), sum(applied)
             FROM {REFUNDS} AND toDate(original_occurred_at) BETWEEN {{from:Date}} AND {{to:Date}}
                 AND {rf}
             GROUP BY 1, 2
         )
         GROUP BY key, currency",
        ek = dim.event(),
        rk = dim.refund(),
        ev = attributed_or_whole(""),
        rf = attributed_or_whole("original_"),
    )
}

fn cohort_sql(dim: Dim) -> String {
    format!(
        "SELECT {ek} AS key, uniqExact(click_id) AS converting_clicks, count() AS conversions
         FROM {EVENTS} AND is_final = 1 AND status = 'attributed' AND {PERIOD_CLICK} AND {seg}
         GROUP BY key",
        ek = dim.event(),
        seg = segment(""),
    )
}

fn cohort_revenue_sql(dim: Dim) -> String {
    format!(
        "SELECT key, currency, toString(sum(gross)) AS gross, toString(sum(refunded)) AS refunded
         FROM (
             SELECT {ek} AS key, toString(currency) AS currency,
                 sum(toDecimal128(ifNull(value, 0), 4)) AS gross, toDecimal128(0, 4) AS refunded
             FROM {EVENTS} AND is_final = 1 AND status = 'attributed' AND {PERIOD_CLICK} AND {seg}
             GROUP BY key, currency
             UNION ALL
             SELECT {rk}, toString(currency), toDecimal128(0, 4), sum(applied)
             FROM {REFUNDS} AND original_status = 'attributed'
                 AND toDate(original_click_at) BETWEEN {{from:Date}} AND {{to:Date}} AND {rseg}
             GROUP BY 1, 2
         )
         GROUP BY key, currency",
        ek = dim.event(),
        rk = dim.refund(),
        seg = segment(""),
        rseg = segment("original_"),
    )
}

fn clicks_sql(key: &str) -> String {
    format!(
        "SELECT {key} AS key, sum(clicks) AS clicks
         FROM trackable_clicks_daily
         WHERE workspace_id = {{workspace_id:String}} AND date BETWEEN {{from:Date}} AND {{to:Date}}
             AND {seg}
         GROUP BY key",
        seg = segment(""),
    )
}

/// Trackable clicks per variant on covered routes. The variant table keeps
/// routes and days only, so it cannot be cut by country, device or browser.
fn variant_clicks_sql() -> &'static str {
    "SELECT variant AS key, sum(clicks) AS clicks
     FROM trackable_clicks_variant_daily
     WHERE workspace_id = {workspace_id:String} AND date BETWEEN {from:Date} AND {to:Date}
         AND (empty({routes:Array(String)}) OR has({routes:Array(String)}, route_id))
         AND ({route:String} = '' OR route_id = {route:String})
     GROUP BY key"
}

fn unattributed_sql() -> String {
    format!("SELECT count() AS n FROM {EVENTS} AND status = 'unattributed' AND {PERIOD_EVENT}")
}

fn lag_sql() -> String {
    format!(
        "SELECT count() AS n, toInt64(quantileExact(0.9)(dateDiff('second', click_at, occurred_at))) AS lag
         FROM {EVENTS} AND is_final = 1 AND status = 'attributed'
             AND occurred_at >= {{now:DateTime64(3, 'UTC')}} - INTERVAL {LAG_SAMPLE_DAYS} DAY"
    )
}

fn funnel_sql() -> String {
    format!(
        "SELECT toUInt32(i) AS stage, countIf(furthest >= i) AS reached, countIf(observed) AS observed_clicks,
             countIf(timed) AS timed_clicks, toInt64(quantileExactIf(0.5)(ms, timed)) AS median_ms
         FROM (
             SELECT i, furthest, mapContains(m, i) AS observed,
                 observed AND (i = 1 OR mapContains(m, i - 1)) AS timed,
                 if(timed, greatest(0, dateDiff('millisecond', if(i = 1, clicked, m[i - 1]), m[i])), 0) AS ms
             FROM (
                 SELECT click_id, any(clicked) AS clicked, max(idx) AS furthest,
                     mapFromArrays(groupArray(idx), groupArray(first_at)) AS m
                 FROM (
                     SELECT click_id, any(click_at) AS clicked,
                         indexOf({{steps:Array(String)}}, step) AS idx, min(occurred_at) AS first_at
                     FROM {EVENTS} AND status = 'attributed' AND {PERIOD_CLICK} AND {seg}
                         AND has({{steps:Array(String)}}, step)
                     GROUP BY click_id, idx
                 )
                 GROUP BY click_id
             )
             ARRAY JOIN range(1, length({{steps:Array(String)}}) + 1) AS i
         )
         GROUP BY stage
         ORDER BY stage",
        seg = segment(""),
    )
}

/// Buckets of the time to convert, in seconds: label and upper bound.
pub const TIME_TO_CONVERT_BUCKETS: [(&str, Option<i64>); 5] = [
    ("<1h", Some(3_600)),
    ("1-24h", Some(86_400)),
    ("1-3d", Some(259_200)),
    ("3-7d", Some(604_800)),
    ("7d+", None),
];

fn time_to_convert_sql() -> String {
    format!(
        "SELECT multiIf(s < 3600, '<1h', s < 86400, '1-24h', s < 259200, '1-3d', s < 604800, '3-7d', '7d+') AS bucket,
             count() AS clicks
         FROM (
             SELECT click_id, dateDiff('second', any(click_at), min(occurred_at)) AS s
             FROM {EVENTS} AND is_final = 1 AND status = 'attributed' AND {PERIOD_CLICK} AND {seg}
             GROUP BY click_id
         )
         GROUP BY bucket",
        seg = segment(""),
    )
}

// ============================================================================
// Rows
// ============================================================================

#[derive(Deserialize)]
struct TotalsRow {
    key: String,
    currency: String,
    conversions: u64,
    gross: Decimal,
    refunded: Decimal,
}

#[derive(Deserialize)]
struct CohortRow {
    key: String,
    converting_clicks: u64,
    conversions: u64,
}

#[derive(Deserialize)]
struct RevenueRow {
    key: String,
    currency: String,
    gross: Decimal,
    refunded: Decimal,
}

#[derive(Deserialize)]
struct ClicksRow {
    key: String,
    clicks: u64,
}

#[derive(Deserialize)]
struct CountRow {
    n: u64,
}

#[derive(Deserialize)]
struct LagRow {
    n: u64,
    lag: i64,
}

#[derive(Deserialize)]
struct FunnelRow {
    stage: u32,
    reached: u64,
    observed_clicks: u64,
    timed_clicks: u64,
    median_ms: i64,
}

#[derive(Deserialize)]
struct BucketRow {
    bucket: String,
    clicks: u64,
}

// ============================================================================
// Results
// ============================================================================

/// Revenue in one currency. Decimal strings.
#[derive(Debug, Clone, Default, PartialEq, Serialize, salvo::oapi::ToSchema)]
pub struct CurrencyFigures {
    pub currency: String,
    /// Final-step events in this currency.
    pub conversions: u64,
    /// Values less refunds.
    #[serde(with = "rust_decimal::serde::str")]
    #[salvo(schema(value_type = String))]
    pub net_revenue: Decimal,
    /// Net revenue per conversion; absent without conversions.
    #[serde(with = "rust_decimal::serde::str_option")]
    #[salvo(schema(value_type = Option<String>))]
    pub average_value: Option<Decimal>,
    /// Attributed net revenue of the period's clicks per trackable click;
    /// absent without trackable clicks.
    #[serde(with = "rust_decimal::serde::str_option")]
    #[salvo(schema(value_type = Option<String>))]
    pub revenue_per_click: Option<Decimal>,
}

/// The key figures of one period.
#[derive(Debug, Clone, Default, PartialEq, Serialize, salvo::oapi::ToSchema)]
pub struct Figures {
    /// Final-step events by event date.
    pub conversions: u64,
    /// Trackable clicks on covered routes.
    pub clicks: u64,
    /// Distinct clicks of the period that converted.
    pub converting_clicks: u64,
    /// converting_clicks / clicks; absent without clicks.
    pub rate: Option<f64>,
    /// By currency, never added together.
    pub currencies: Vec<CurrencyFigures>,
    /// Unattributed events by event date; absent when a segment filter is set.
    pub unattributed: Option<u64>,
}

#[derive(Debug, Clone, Serialize, salvo::oapi::ToSchema)]
pub struct Summary {
    pub current: Figures,
    pub previous: Figures,
    /// Click dates from this one on can still change (YYYY-MM-DD).
    pub incomplete_from: NaiveDate,
}

#[derive(Debug, Clone, PartialEq, Serialize, salvo::oapi::ToSchema)]
pub struct Day {
    pub date: NaiveDate,
    /// Final-step events on this date.
    pub conversions: u64,
    /// Net revenue on this date, by currency. Decimal strings.
    pub revenue: BTreeMap<String, String>,
    /// Trackable clicks made on this date.
    pub clicks: u64,
    /// Of those, the ones that converted.
    pub converting_clicks: u64,
    pub rate: Option<f64>,
    /// The rate can still rise.
    pub incomplete: bool,
}

#[derive(Debug, Clone, Serialize, salvo::oapi::ToSchema)]
pub struct Timeseries {
    pub days: Vec<Day>,
    pub incomplete_from: NaiveDate,
}

#[derive(Debug, Clone, PartialEq, Serialize, salvo::oapi::ToSchema)]
pub struct FunnelStage {
    /// Step key; empty for the clicks stage.
    pub step: String,
    /// Clicks at this stage, observed or inferred.
    pub clicks: u64,
    /// Clicks that fired this step themselves.
    pub observed: u64,
    /// Share of the previous stage; absent when it had none.
    pub completion: Option<f64>,
    /// Median time from the previous stage in milliseconds, over clicks
    /// observed at both; absent with fewer than 5 such clicks.
    pub median_ms: Option<i64>,
    /// Clicks the median was taken over.
    pub timed_clicks: u64,
}

#[derive(Debug, Clone, Serialize, salvo::oapi::ToSchema)]
pub struct Funnel {
    /// Trackable clicks first, then each step.
    pub stages: Vec<FunnelStage>,
}

#[derive(Debug, Clone, PartialEq, Serialize, salvo::oapi::ToSchema)]
pub struct Bucket {
    pub bucket: String,
    pub clicks: u64,
}

/// One row of a breakdown, by click date.
#[derive(Debug, Clone, PartialEq, Serialize, salvo::oapi::ToSchema)]
pub struct BreakdownRow {
    pub key: String,
    /// Trackable clicks; absent for sources, which clicks do not have.
    pub clicks: Option<u64>,
    pub converting_clicks: u64,
    pub conversions: u64,
    pub rate: Option<f64>,
    /// Net revenue by currency. Decimal strings.
    pub revenue: BTreeMap<String, String>,
}

// ============================================================================
// Store
// ============================================================================

#[derive(Clone)]
pub struct ConversionStatsStore {
    http_client: reqwest::Client,
    url: String,
    user: String,
    password: String,
    database: String,
}

struct Params(Vec<(String, String)>);

impl Params {
    fn new(workspace_id: &str, conversion_id: &str, q: &StatsRequest) -> Self {
        let s = &q.segment;
        let v = |o: &Option<String>| o.clone().unwrap_or_default();
        Self(vec![
            ("workspace_id".into(), workspace_id.into()),
            ("conversion_id".into(), conversion_id.into()),
            ("routes".into(), array(&q.routes)),
            ("steps".into(), array(&q.steps)),
            ("route".into(), v(&s.route_id)),
            ("country".into(), v(&s.country)),
            ("device".into(), v(&s.device)),
            ("browser".into(), v(&s.browser)),
            ("segmented".into(), (s.is_set() as u8).to_string()),
            ("from".into(), q.from.to_string()),
            ("to".into(), q.to.to_string()),
            ("now".into(), q.now().format("%Y-%m-%d %H:%M:%S%.3f").to_string()),
        ])
    }

    fn period(&self, from: NaiveDate, to: NaiveDate) -> Self {
        let mut p = Self(self.0.clone());
        for (k, v) in p.0.iter_mut() {
            match k.as_str() {
                "from" => *v = from.to_string(),
                "to" => *v = to.to_string(),
                _ => {}
            }
        }
        p
    }
}

/// An `Array(String)` parameter value.
fn array(values: &[String]) -> String {
    let quoted: Vec<String> = values
        .iter()
        .map(|v| format!("'{}'", v.replace('\\', "\\\\").replace('\'', "\\'")))
        .collect();
    format!("[{}]", quoted.join(","))
}

fn ratio(n: u64, d: u64) -> Option<f64> {
    (d > 0).then(|| n as f64 / d as f64)
}

fn per(n: Decimal, d: u64) -> Option<Decimal> {
    (d > 0).then(|| (n / Decimal::from(d)).round_dp(4))
}

impl ConversionStatsStore {
    pub fn new(url: &str, user: &str, password: &str, database: &str) -> Self {
        Self {
            http_client: reqwest::Client::new(),
            url: url.into(),
            user: user.into(),
            password: password.into(),
            database: database.into(),
        }
    }

    async fn fetch<T: DeserializeOwned>(&self, sql: &str, params: &Params) -> Result<Vec<T>> {
        let mut query: Vec<(String, String)> = vec![
            ("user".into(), self.user.clone()),
            ("password".into(), self.password.clone()),
            ("database".into(), self.database.clone()),
            ("readonly".into(), "2".into()),
            ("output_format_json_quote_decimals".into(), "1".into()),
            ("output_format_json_quote_64bit_integers".into(), "0".into()),
        ];
        query.extend(params.0.iter().map(|(k, v)| (format!("param_{k}"), v.clone())));
        let response = self
            .http_client
            .post(&self.url)
            .query(&query)
            .body(format!("{sql}\nFORMAT JSONEachRow"))
            .send()
            .await?;
        let (status, text) = (response.status(), response.text().await?);
        if !status.is_success() {
            bail!("ClickHouse: {text}");
        }
        text.lines()
            .map(|l| serde_json::from_str(l).map_err(Into::into))
            .collect()
    }

    async fn clicks(&self, dim: Dim, p: &Params) -> Result<HashMap<String, u64>> {
        let Some(key) = dim.clicks() else {
            return Ok(HashMap::new());
        };
        let rows: Vec<ClicksRow> = self.fetch(&clicks_sql(key), p).await?;
        Ok(rows.into_iter().map(|r| (r.key, r.clicks)).collect())
    }

    /// Trackable clicks by the breakdown's key, or `None` when they can't be
    /// counted for it: then the breakdown has no clicks and no rate.
    async fn breakdown_clicks(&self, dim: Dim, q: &StatsRequest, p: &Params) -> Result<Option<HashMap<String, u64>>> {
        if dim == Dim::Variant {
            let s = &q.segment;
            let cut = [&s.country, &s.device, &s.browser]
                .iter()
                .any(|f| f.as_deref().is_some_and(|v| !v.is_empty()));
            if cut {
                return Ok(None);
            }
            let rows: Vec<ClicksRow> = self.fetch(variant_clicks_sql(), p).await?;
            return Ok(Some(rows.into_iter().map(|r| (r.key, r.clicks)).collect()));
        }
        if dim.clicks().is_none() {
            return Ok(None);
        }
        Ok(Some(self.clicks(dim, p).await?))
    }

    async fn cohort(&self, dim: Dim, p: &Params) -> Result<HashMap<String, CohortRow>> {
        let rows: Vec<CohortRow> = self.fetch(&cohort_sql(dim), p).await?;
        Ok(rows.into_iter().map(|r| (r.key.clone(), r)).collect())
    }

    /// Net revenue by key and currency.
    async fn cohort_revenue(&self, dim: Dim, p: &Params) -> Result<HashMap<String, BTreeMap<String, Decimal>>> {
        let rows: Vec<RevenueRow> = self.fetch(&cohort_revenue_sql(dim), p).await?;
        let mut out: HashMap<String, BTreeMap<String, Decimal>> = HashMap::new();
        for r in rows {
            *out.entry(r.key).or_default().entry(r.currency).or_default() += r.gross - r.refunded;
        }
        Ok(out)
    }

    async fn totals(&self, dim: Dim, p: &Params) -> Result<Vec<TotalsRow>> {
        self.fetch(&totals_sql(dim), p).await
    }

    async fn figures(&self, q: &StatsRequest, p: &Params) -> Result<Figures> {
        let segmented = q.segment.is_set();
        let (totals, cohort, revenue, clicks, unattributed) = futures::try_join!(
            self.totals(Dim::None, p),
            self.cohort(Dim::None, p),
            self.cohort_revenue(Dim::None, p),
            self.clicks(Dim::None, p),
            async {
                if segmented {
                    Ok(None)
                } else {
                    let rows: Vec<CountRow> = self.fetch(&unattributed_sql(), p).await?;
                    Ok(Some(rows.first().map_or(0, |r| r.n)))
                }
            },
        )?;
        let clicks = clicks.get("").copied().unwrap_or(0);
        let (converting_clicks, _) = cohort.get("").map_or((0, 0), |c| (c.converting_clicks, c.conversions));
        let cohort_revenue = revenue.get("").cloned().unwrap_or_default();

        let mut by_currency: BTreeMap<String, (u64, Decimal)> = BTreeMap::new();
        for t in &totals {
            let e = by_currency.entry(t.currency.clone()).or_default();
            e.0 += t.conversions;
            e.1 += t.gross - t.refunded;
        }
        for currency in cohort_revenue.keys() {
            by_currency.entry(currency.clone()).or_default();
        }
        let currencies = by_currency
            .into_iter()
            .map(|(currency, (conversions, net_revenue))| CurrencyFigures {
                conversions,
                net_revenue,
                average_value: per(net_revenue, conversions),
                revenue_per_click: per(cohort_revenue.get(&currency).copied().unwrap_or_default(), clicks),
                currency,
            })
            .collect();
        Ok(Figures {
            conversions: totals.iter().map(|t| t.conversions).sum(),
            clicks,
            converting_clicks,
            rate: ratio(converting_clicks, clicks),
            currencies,
            unattributed,
        })
    }

    /// The first click date that can still change: the 90th percentile of
    /// the time from click to conversion, at least 72 hours and at most the
    /// window; the window when there is too little history.
    async fn incomplete_from(&self, q: &StatsRequest, p: &Params) -> Result<NaiveDate> {
        let rows: Vec<LagRow> = self.fetch(&lag_sql(), p).await?;
        let window = Duration::days(q.window_days.into());
        let lag = match rows.first() {
            Some(r) if r.n >= LAG_MIN_EVENTS => {
                Duration::seconds(r.lag).clamp(Duration::hours(LATE_HORIZON_HOURS), window.max(Duration::hours(LATE_HORIZON_HOURS)))
            }
            _ => window.max(Duration::hours(LATE_HORIZON_HOURS)),
        };
        Ok((q.now() - lag).date_naive())
    }

    pub async fn summary(&self, workspace_id: &str, conversion_id: &str, q: &StatsRequest) -> Result<Summary> {
        q.validate()?;
        let p = Params::new(workspace_id, conversion_id, q);
        let (pf, pt) = q.previous();
        let previous_params = p.period(pf, pt);
        let (current, previous, incomplete_from) = futures::try_join!(
            self.figures(q, &p),
            self.figures(q, &previous_params),
            self.incomplete_from(q, &p),
        )?;
        Ok(Summary { current, previous, incomplete_from })
    }

    pub async fn timeseries(&self, workspace_id: &str, conversion_id: &str, q: &StatsRequest) -> Result<Timeseries> {
        q.validate()?;
        let p = Params::new(workspace_id, conversion_id, q);
        let (totals, cohort, clicks, incomplete_from) = futures::try_join!(
            self.totals(Dim::EventDate, &p),
            self.cohort(Dim::ClickDate, &p),
            self.clicks(Dim::ClickDate, &p),
            self.incomplete_from(q, &p),
        )?;
        let mut conversions: HashMap<String, u64> = HashMap::new();
        let mut revenue: HashMap<String, BTreeMap<String, Decimal>> = HashMap::new();
        for t in totals {
            *conversions.entry(t.key.clone()).or_default() += t.conversions;
            *revenue.entry(t.key).or_default().entry(t.currency).or_default() += t.gross - t.refunded;
        }
        let days = q
            .dates()
            .map(|date| {
                let key = date.to_string();
                let clicks = clicks.get(&key).copied().unwrap_or(0);
                let converting_clicks = cohort.get(&key).map_or(0, |c| c.converting_clicks);
                Day {
                    date,
                    conversions: conversions.get(&key).copied().unwrap_or(0),
                    revenue: revenue
                        .get(&key)
                        .map(|m| m.iter().map(|(c, v)| (c.clone(), v.normalize().to_string())).collect())
                        .unwrap_or_default(),
                    clicks,
                    converting_clicks,
                    rate: ratio(converting_clicks, clicks),
                    incomplete: date >= incomplete_from,
                }
            })
            .collect();
        Ok(Timeseries { days, incomplete_from })
    }

    pub async fn funnel(&self, workspace_id: &str, conversion_id: &str, q: &StatsRequest) -> Result<Funnel> {
        q.validate()?;
        let p = Params::new(workspace_id, conversion_id, q);
        let (clicks, rows) = futures::try_join!(
            self.clicks(Dim::None, &p),
            async {
                if q.steps.is_empty() {
                    Ok(Vec::new())
                } else {
                    self.fetch::<FunnelRow>(&funnel_sql(), &p).await
                }
            },
        )?;
        let clicks = clicks.get("").copied().unwrap_or(0);
        let mut stages = vec![FunnelStage {
            step: String::new(),
            clicks,
            observed: clicks,
            completion: None,
            median_ms: None,
            timed_clicks: 0,
        }];
        let rows: HashMap<u32, FunnelRow> = rows.into_iter().map(|r| (r.stage, r)).collect();
        for (n, step) in q.steps.iter().enumerate() {
            let previous = stages.last().map_or(0, |s| s.clicks);
            let r = rows.get(&(n as u32 + 1));
            let (reached, observed, timed, median) =
                r.map_or((0, 0, 0, 0), |r| (r.reached, r.observed_clicks, r.timed_clicks, r.median_ms));
            stages.push(FunnelStage {
                step: step.clone(),
                clicks: reached,
                observed,
                completion: ratio(reached, previous),
                median_ms: (timed >= MIN_TIMED_CLICKS).then_some(median),
                timed_clicks: timed,
            });
        }
        Ok(Funnel { stages })
    }

    pub async fn time_to_convert(&self, workspace_id: &str, conversion_id: &str, q: &StatsRequest) -> Result<Vec<Bucket>> {
        q.validate()?;
        let p = Params::new(workspace_id, conversion_id, q);
        let rows: Vec<BucketRow> = self.fetch(&time_to_convert_sql(), &p).await?;
        let rows: HashMap<String, u64> = rows.into_iter().map(|r| (r.bucket, r.clicks)).collect();
        Ok(TIME_TO_CONVERT_BUCKETS
            .iter()
            .map(|(label, _)| Bucket {
                bucket: (*label).into(),
                clicks: rows.get(*label).copied().unwrap_or(0),
            })
            .collect())
    }

    /// Attributed conversions by click date, grouped by `dim`, most
    /// conversions first.
    pub async fn breakdown(&self, workspace_id: &str, conversion_id: &str, q: &StatsRequest, dim: Dim) -> Result<Vec<BreakdownRow>> {
        q.validate()?;
        ensure!(
            matches!(dim, Dim::Route | Dim::Country | Dim::Device | Dim::Browser | Dim::Source | Dim::Variant),
            "not a breakdown"
        );
        let p = Params::new(workspace_id, conversion_id, q);
        let (cohort, revenue, clicks) = futures::try_join!(
            self.cohort(dim, &p),
            self.cohort_revenue(dim, &p),
            self.breakdown_clicks(dim, q, &p),
        )?;
        let with_clicks = clicks.is_some();
        let clicks = clicks.unwrap_or_default();
        let mut keys: Vec<&String> = cohort.keys().chain(revenue.keys()).chain(clicks.keys()).collect();
        keys.sort();
        keys.dedup();
        let mut rows: Vec<BreakdownRow> = keys
            .into_iter()
            .map(|key| {
                let (converting_clicks, conversions) =
                    cohort.get(key).map_or((0, 0), |c| (c.converting_clicks, c.conversions));
                let clicks = with_clicks.then(|| clicks.get(key).copied().unwrap_or(0));
                BreakdownRow {
                    key: key.clone(),
                    clicks,
                    converting_clicks,
                    conversions,
                    rate: clicks.and_then(|c| ratio(converting_clicks, c)),
                    revenue: revenue
                        .get(key)
                        .map(|m| m.iter().map(|(c, v)| (c.clone(), v.normalize().to_string())).collect())
                        .unwrap_or_default(),
                }
            })
            .collect();
        rows.sort_by(|a, b| {
            b.conversions
                .cmp(&a.conversions)
                .then(b.clicks.cmp(&a.clicks))
                .then(a.key.cmp(&b.key))
        });
        Ok(rows)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request(from: &str, to: &str) -> StatsRequest {
        StatsRequest {
            from: from.parse().unwrap(),
            to: to.parse().unwrap(),
            routes: vec![],
            window_days: 30,
            steps: vec![],
            segment: Segment::default(),
            now: None,
        }
    }

    #[test]
    fn previous_period_has_equal_length() {
        let q = request("2026-03-01", "2026-03-30");
        assert_eq!(q.previous(), ("2026-01-30".parse().unwrap(), "2026-02-28".parse().unwrap()));
        let q = request("2026-03-01", "2026-03-01");
        assert_eq!(q.previous(), ("2026-02-28".parse().unwrap(), "2026-02-28".parse().unwrap()));
    }

    #[test]
    fn periods_are_limited() {
        assert!(request("2026-03-02", "2026-03-01").validate().is_err());
        assert!(request("2025-01-01", "2026-01-01").validate().is_ok());
        assert!(request("2025-01-01", "2026-01-02").validate().is_err());
    }

    #[test]
    fn array_parameters_are_escaped() {
        assert_eq!(array(&[]), "[]");
        assert_eq!(array(&["a'b".into(), "c\\".into()]), r"['a\'b','c\\']");
    }

    #[test]
    fn empty_segment_values_do_not_count() {
        let mut s = Segment::default();
        assert!(!s.is_set());
        s.country = Some(String::new());
        assert!(!s.is_set());
        s.country = Some("DE".into());
        assert!(s.is_set());
    }

    #[test]
    fn no_clicks_means_no_rate() {
        assert_eq!(ratio(0, 0), None);
        assert_eq!(ratio(1, 4), Some(0.25));
        assert_eq!(per(Decimal::new(10, 0), 0), None);
    }
}
