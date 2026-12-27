use async_trait::async_trait;
use anyhow::Result;
use serde::{Deserialize, Deserializer, Serialize};
use chrono::{DateTime, Utc};
use tracing::{debug, error, warn};
use crate::core::clickstream_store::ClickStreamStore;
use crate::model::clickstream::{ClickStreamItem, ClickStreamQuery, ClickStreamResponse};
use crate::dto::clickstream_dto::{ActivityCellDto, SourcesStatsDto, SummaryStatsDto, VariantsStatsDto};

/// Custom deserializer for ClickHouse UInt8 (0/1) to bool
fn deserialize_uint8_as_bool<'de, D>(deserializer: D) -> Result<bool, D::Error>
where
    D: Deserializer<'de>,
{
    use serde::de::Error;
    
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum BoolOrInt {
        Bool(bool),
        Int(u8),
    }
    
    match BoolOrInt::deserialize(deserializer)? {
        BoolOrInt::Bool(b) => Ok(b),
        BoolOrInt::Int(i) => match i {
            0 => Ok(false),
            1 => Ok(true),
            _ => Err(Error::custom(format!("Invalid boolean value: {}", i))),
        },
    }
}

/// ClickHouse row structure for click stream data (JSON deserialization)
#[derive(Debug, Serialize, Deserialize)]
struct ClickStreamRow {
    id: String,
    owner_id: String,
    creator_id: String,
    route_id: String,
    workspace_id: String,
    #[serde(with = "clickhouse_datetime_format")]
    created: DateTime<Utc>,
    dest: String,
    ip: String,
    continent: Option<String>,
    country: Option<String>,
    location: Option<String>,
    os_family: Option<String>,
    os_version: Option<String>,
    user_agent_family: Option<String>,
    user_agent_version: Option<String>,
    device_brand: Option<String>,
    device_family: Option<String>,
    device_model: Option<String>,
    #[serde(default, with = "clickhouse_datetime_format_opt")]
    session_first: Option<DateTime<Utc>>,
    session_clicks: Option<u64>,
    #[serde(deserialize_with = "deserialize_uint8_as_bool")]
    is_unique: bool,
    #[serde(deserialize_with = "deserialize_uint8_as_bool")]
    is_bot: bool,
}

/// Custom deserializer for ClickHouse DateTime format (YYYY-MM-DD HH:MM:SS.mmm)
mod clickhouse_datetime_format {
    use chrono::{DateTime, NaiveDateTime, Utc};
    use serde::{self, Deserialize, Deserializer, Serializer};

    pub fn serialize<S>(date: &DateTime<Utc>, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let s = format!("{}", date.format("%Y-%m-%d %H:%M:%S%.3f"));
        serializer.serialize_str(&s)
    }

    pub fn deserialize<'de, D>(deserializer: D) -> Result<DateTime<Utc>, D::Error>
    where
        D: Deserializer<'de>,
    {
        let s = String::deserialize(deserializer)?;
        
        // Try parsing with milliseconds first (DateTime64(3))
        if let Ok(dt) = NaiveDateTime::parse_from_str(&s, "%Y-%m-%d %H:%M:%S%.3f") {
            return Ok(DateTime::<Utc>::from_naive_utc_and_offset(dt, Utc));
        }
        
        // Try parsing with full fractional seconds (%.f)
        if let Ok(dt) = NaiveDateTime::parse_from_str(&s, "%Y-%m-%d %H:%M:%S%.f") {
            return Ok(DateTime::<Utc>::from_naive_utc_and_offset(dt, Utc));
        }
        
        // Fallback to DateTime without fractional seconds
        if let Ok(dt) = NaiveDateTime::parse_from_str(&s, "%Y-%m-%d %H:%M:%S") {
            return Ok(DateTime::<Utc>::from_naive_utc_and_offset(dt, Utc));
        }
        
        Err(serde::de::Error::custom(format!("Failed to parse datetime: {}", s)))
    }
}

/// Custom deserializer for optional ClickHouse DateTime
mod clickhouse_datetime_format_opt {
    use chrono::{DateTime, NaiveDateTime, Utc};
    use serde::{self, Deserialize, Deserializer, Serializer};

    pub fn serialize<S>(date: &Option<DateTime<Utc>>, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        match date {
            Some(dt) => {
                let s = format!("{}", dt.format("%Y-%m-%d %H:%M:%S%.3f"));
                serializer.serialize_some(&s)
            }
            None => serializer.serialize_none(),
        }
    }

    pub fn deserialize<'de, D>(deserializer: D) -> Result<Option<DateTime<Utc>>, D::Error>
    where
        D: Deserializer<'de>,
    {
        let s: Option<String> = Option::deserialize(deserializer)?;
        match s {
            Some(s) if !s.is_empty() => {
                // Try parsing with milliseconds first (DateTime64(3))
                if let Ok(dt) = NaiveDateTime::parse_from_str(&s, "%Y-%m-%d %H:%M:%S%.3f") {
                    return Ok(Some(DateTime::<Utc>::from_naive_utc_and_offset(dt, Utc)));
                }
                
                // Try parsing with full fractional seconds (%.f)
                if let Ok(dt) = NaiveDateTime::parse_from_str(&s, "%Y-%m-%d %H:%M:%S%.f") {
                    return Ok(Some(DateTime::<Utc>::from_naive_utc_and_offset(dt, Utc)));
                }
                
                // Fallback to DateTime without fractional seconds
                if let Ok(dt) = NaiveDateTime::parse_from_str(&s, "%Y-%m-%d %H:%M:%S") {
                    return Ok(Some(DateTime::<Utc>::from_naive_utc_and_offset(dt, Utc)));
                }
                
                Err(serde::de::Error::custom(format!("Failed to parse datetime: {}", s)))
            }
            _ => Ok(None),
        }
    }
}

/// ClickHouse row structure for count queries
#[derive(Debug, Serialize, Deserialize)]
struct CountRow {
    count: u64,
}

/// One query's filters. Values travel as ClickHouse query parameters
/// (`{name:Type}` in the SQL, `param_name` in the request), never as SQL
/// text, so they need no escaping and can't change the query.
#[derive(Default)]
struct Filter {
    conditions: Vec<String>,
    params: Vec<(String, String)>,
}

impl Filter {
    /// `column = value`, when there is a value.
    fn equals(&mut self, column: &str, value: Option<&str>) -> &mut Self {
        if let Some(value) = value {
            self.conditions.push(format!("{column} = {{{column}:String}}"));
            self.params.push((column.to_string(), value.to_string()));
        }
        self
    }

    /// `route_id` is one of `ids`. An empty list matches nothing, not everything.
    fn route_ids(&mut self, ids: Option<&[String]>) -> &mut Self {
        if let Some(ids) = ids {
            if ids.is_empty() {
                self.conditions.push("0".to_string());
            } else {
                self.conditions.push("route_id IN {route_ids:Array(String)}".to_string());
                self.params.push(("route_ids".to_string(), array_param(ids)));
            }
        }
        self
    }

    /// `column` from `from` to `to`, both included. Each bound is a date or a
    /// date and time in any common format (`2026-12-01`, `2026-12-01 10:00:00`,
    /// `2026-12-01T10:00:00Z`). With `as_date`, a bound is cut to its day.
    fn period(&mut self, column: &str, as_date: bool, from: Option<&str>, to: Option<&str>) -> &mut Self {
        for (name, op, value) in [("from", ">=", from), ("to", "<=", to)] {
            if let Some(value) = value {
                let bound = format!("parseDateTimeBestEffort({{{name}:String}})");
                let bound = if as_date { format!("toDate({bound})") } else { bound };
                self.conditions.push(format!("{column} {op} {bound}"));
                self.params.push((name.to_string(), value.to_string()));
            }
        }
        self
    }

    /// `created` within the query's period, to the millisecond.
    fn created(&mut self, from: Option<&DateTime<Utc>>, to: Option<&DateTime<Utc>>) -> &mut Self {
        for (name, op, value) in [("created_from", ">=", from), ("created_to", "<=", to)] {
            if let Some(value) = value {
                self.conditions.push(format!("created {op} {{{name}:DateTime64(3)}}"));
                self.params.push((name.to_string(), value.format("%Y-%m-%d %H:%M:%S%.3f").to_string()));
            }
        }
        self
    }

    fn where_clause(&self) -> String {
        if self.conditions.is_empty() {
            String::new()
        } else {
            format!("WHERE {}", self.conditions.join(" AND "))
        }
    }
}

/// `ids` as a ClickHouse `Array(String)` parameter value: `['a','b\'c']`.
/// The quoting is the parameter's text format, parsed as data, not SQL.
fn array_param(ids: &[String]) -> String {
    let quoted: Vec<String> = ids
        .iter()
        .map(|id| format!("'{}'", id.replace('\\', "\\\\").replace('\'', "\\'")))
        .collect();
    format!("[{}]", quoted.join(","))
}

/// A query and its parameters.
struct Sql {
    text: String,
    params: Vec<(String, String)>,
}

impl Sql {
    fn new(text: String, filter: Filter) -> Self {
        Self { text, params: filter.params }
    }
}

/// Filters on the aggregate tables: owner, workspace and one route.
fn stats_filter(owner_id: Option<&str>, workspace_id: Option<&str>, route_id: Option<&str>) -> Filter {
    let mut filter = Filter::default();
    filter
        .equals("owner_id", owner_id)
        .equals("workspace_id", workspace_id)
        .equals("route_id", route_id);
    filter
}

/// Clicks per day, oldest first, as charts draw them.
///
/// In these queries an output alias such as `total_clicks` hides the stored
/// column of the same name, so a column used again inside another aggregate
/// is named with its table: `sum(clicks_daily.total_clicks)`.
fn daily_sql(owner_id: Option<&str>, workspace_id: Option<&str>, route_id: Option<&str>, from_date: Option<&str>, to_date: Option<&str>) -> Sql {
    let mut filter = stats_filter(owner_id, workspace_id, route_id);
    filter.period("date", true, from_date, to_date);
    Sql::new(
        format!(
            "SELECT date, sum(total_clicks) AS total_clicks, sum(unique_clicks) AS unique_clicks, \
             sum(bot_clicks) AS bot_clicks, sum(clicks_daily.total_clicks) - sum(clicks_daily.bot_clicks) AS human_clicks, \
             uniqCombinedMerge(unique_ips) AS unique_ips \
             FROM clicks_daily {} GROUP BY date ORDER BY date FORMAT JSONEachRow",
            filter.where_clause()
        ),
        filter,
    )
}

/// Clicks per hour, oldest first, as charts draw them.
fn hourly_sql(owner_id: Option<&str>, workspace_id: Option<&str>, route_id: Option<&str>, from_hour: Option<&str>, to_hour: Option<&str>) -> Sql {
    let mut filter = stats_filter(owner_id, workspace_id, route_id);
    filter.period("hour", false, from_hour, to_hour);
    Sql::new(
        format!(
            "SELECT hour, sum(total_clicks) AS total_clicks, sum(unique_clicks) AS unique_clicks, \
             sumIf(clicks_hourly.total_clicks, is_bot = 1) AS bot_clicks, sumIf(clicks_hourly.total_clicks, is_bot = 0) AS human_clicks, \
             uniqCombinedMerge(unique_ips) AS unique_ips \
             FROM clicks_hourly {} GROUP BY hour ORDER BY hour FORMAT JSONEachRow",
            filter.where_clause()
        ),
        filter,
    )
}

/// Clicks per location, most first.
fn geographic_sql(owner_id: Option<&str>, workspace_id: Option<&str>, route_id: Option<&str>, from_date: Option<&str>, to_date: Option<&str>) -> Sql {
    let mut filter = stats_filter(owner_id, workspace_id, route_id);
    filter.period("date", true, from_date, to_date);
    Sql::new(
        format!(
            "SELECT country, continent, location, sum(total_clicks) AS total_clicks, \
             sum(unique_clicks) AS unique_clicks, uniqCombinedMerge(unique_ips) AS unique_ips \
             FROM clicks_geo_daily {} \
             GROUP BY country, continent, location ORDER BY total_clicks DESC LIMIT 100 FORMAT JSONEachRow",
            filter.where_clause()
        ),
        filter,
    )
}

/// Clicks per device family and OS, most first.
fn device_sql(owner_id: Option<&str>, workspace_id: Option<&str>, route_id: Option<&str>, from_date: Option<&str>, to_date: Option<&str>) -> Sql {
    let mut filter = stats_filter(owner_id, workspace_id, route_id);
    filter.period("date", true, from_date, to_date);
    Sql::new(
        format!(
            "SELECT device_family, os_family, sum(total_clicks) AS total_clicks, sum(unique_clicks) AS unique_clicks \
             FROM clicks_device_daily {} \
             GROUP BY device_family, os_family ORDER BY total_clicks DESC LIMIT 100 FORMAT JSONEachRow",
            filter.where_clause()
        ),
        filter,
    )
}

/// Clicks per browser and version, most first.
fn browser_sql(owner_id: Option<&str>, workspace_id: Option<&str>, route_id: Option<&str>, from_date: Option<&str>, to_date: Option<&str>) -> Sql {
    let mut filter = stats_filter(owner_id, workspace_id, route_id);
    filter.period("date", true, from_date, to_date);
    Sql::new(
        format!(
            "SELECT user_agent_family, user_agent_version, sum(total_clicks) AS total_clicks, sum(unique_clicks) AS unique_clicks \
             FROM clicks_browser_daily {} \
             GROUP BY user_agent_family, user_agent_version ORDER BY total_clicks DESC LIMIT 100 FORMAT JSONEachRow",
            filter.where_clause()
        ),
        filter,
    )
}

/// Clicks per route, most clicked first. With `route_ids`, only those routes
/// are counted and the limit is the number of ids, so every one of them that
/// has clicks is returned.
fn route_performance_sql(
    owner_id: Option<&str>,
    workspace_id: Option<&str>,
    route_ids: Option<&[String]>,
    from_date: Option<&str>,
    to_date: Option<&str>,
    limit: Option<u32>,
) -> Sql {
    let mut filter = stats_filter(owner_id, workspace_id, None);
    filter.route_ids(route_ids).period("date", true, from_date, to_date);
    let limit = match route_ids {
        Some(ids) => ids.len().max(1) as u32,
        None => limit.unwrap_or(50),
    };
    Sql::new(
        format!(
            "SELECT route_id, sum(total_clicks) AS total_clicks, sum(unique_clicks) AS unique_visitors, \
             sum(bot_clicks) AS bot_clicks, sum(clicks_daily.total_clicks) - sum(clicks_daily.bot_clicks) AS human_clicks, \
             uniqCombinedMerge(countries) AS countries_reached, uniqCombinedMerge(device_types) AS device_types \
             FROM clicks_daily {} \
             GROUP BY route_id ORDER BY total_clicks DESC LIMIT {} FORMAT JSONEachRow",
            filter.where_clause(),
            limit
        ),
        filter,
    )
}

/// Clicks per destination, most first.
fn top_destinations_sql(owner_id: Option<&str>, workspace_id: Option<&str>, route_id: Option<&str>, from_date: Option<&str>, to_date: Option<&str>, limit: Option<u32>) -> Sql {
    let mut filter = stats_filter(owner_id, workspace_id, route_id);
    filter.period("date", true, from_date, to_date);
    Sql::new(
        format!(
            "SELECT dest, sum(total_clicks) AS total_clicks, sum(unique_clicks) AS unique_visitors \
             FROM clicks_destinations_daily {} \
             GROUP BY dest ORDER BY total_clicks DESC LIMIT {} FORMAT JSONEachRow",
            filter.where_clause(),
            limit.unwrap_or(20)
        ),
        filter,
    )
}

/// Bot and human clicks.
fn traffic_type_sql(owner_id: Option<&str>, workspace_id: Option<&str>, route_id: Option<&str>, from_hour: Option<&str>, to_hour: Option<&str>) -> Sql {
    let mut filter = stats_filter(owner_id, workspace_id, route_id);
    filter.period("hour", false, from_hour, to_hour);
    Sql::new(
        format!(
            "SELECT is_bot, sum(total_clicks) AS total_clicks, uniqCombinedMerge(unique_ips) AS unique_ips \
             FROM clicks_hourly {} \
             GROUP BY is_bot ORDER BY is_bot FORMAT JSONEachRow",
            filter.where_clause()
        ),
        filter,
    )
}

/// Aggregate-table filters with a period of days.
fn daily_filter(owner_id: Option<&str>, workspace_id: Option<&str>, route_id: Option<&str>, from_date: Option<&str>, to_date: Option<&str>) -> Filter {
    let mut filter = stats_filter(owner_id, workspace_id, route_id);
    filter.period("date", true, from_date, to_date);
    filter
}

/// Totals of the whole period. Distinct visitors are merged across the
/// period, never added up per day.
fn summary_sql(owner_id: Option<&str>, workspace_id: Option<&str>, route_id: Option<&str>, from_date: Option<&str>, to_date: Option<&str>) -> Sql {
    let filter = daily_filter(owner_id, workspace_id, route_id, from_date, to_date);
    Sql::new(
        format!(
            "SELECT sum(total_clicks) AS total_clicks, sum(unique_clicks) AS unique_clicks, \
             sum(bot_clicks) AS bot_clicks, uniqCombinedMerge(unique_ips) AS visitors \
             FROM clicks_daily {} FORMAT JSONEachRow",
            filter.where_clause()
        ),
        filter,
    )
}

/// Whether ClickHouse knows time zone `tz`.
fn time_zone_sql(tz: &str) -> Sql {
    let filter = Filter { conditions: vec![], params: vec![("tz".into(), tz.into())] };
    Sql::new(
        "SELECT count() AS count FROM system.time_zones WHERE time_zone = {tz:String} FORMAT JSONEachRow".into(),
        filter,
    )
}

/// Clicks per weekday and hour of day in time zone `tz`. The hours are
/// stored in UTC, so in a zone with a half-hour offset each hour is counted
/// in the local hour it starts in.
fn activity_sql(owner_id: Option<&str>, workspace_id: Option<&str>, route_id: Option<&str>, from_date: Option<&str>, to_date: Option<&str>, tz: &str) -> Sql {
    let mut filter = stats_filter(owner_id, workspace_id, route_id);
    filter.period("toDate(hour)", true, from_date, to_date);
    filter.params.push(("tz".into(), tz.into()));
    Sql::new(
        format!(
            "SELECT toDayOfWeek(toTimeZone(hour, {{tz:String}})) AS weekday, \
             toHour(toTimeZone(hour, {{tz:String}})) AS hour_of_day, \
             sum(total_clicks) AS total_clicks, sum(unique_clicks) AS unique_clicks \
             FROM clicks_hourly {} \
             GROUP BY weekday, hour_of_day ORDER BY weekday, hour_of_day FORMAT JSONEachRow",
            filter.where_clause()
        ),
        filter,
    )
}

/// The largest traffic sources, most clicks first.
fn sources_sql(owner_id: Option<&str>, workspace_id: Option<&str>, route_id: Option<&str>, from_date: Option<&str>, to_date: Option<&str>, limit: Option<u32>) -> Sql {
    let filter = daily_filter(owner_id, workspace_id, route_id, from_date, to_date);
    Sql::new(
        format!(
            "SELECT source, sum(total_clicks) AS total_clicks, sum(unique_clicks) AS unique_clicks, \
             uniqCombinedMerge(unique_ips) AS unique_ips \
             FROM clicks_sources_daily {} \
             GROUP BY source ORDER BY total_clicks DESC, source LIMIT {} FORMAT JSONEachRow",
            filter.where_clause(),
            limit.unwrap_or(10).clamp(1, 100)
        ),
        filter,
    )
}

/// Clicks per variant, most clicks first. Clicks on routes without
/// conditional routing (variant '') are left out of the rows.
fn variants_sql(owner_id: Option<&str>, workspace_id: Option<&str>, route_id: Option<&str>, from_date: Option<&str>, to_date: Option<&str>) -> Sql {
    let mut filter = daily_filter(owner_id, workspace_id, route_id, from_date, to_date);
    filter.conditions.push("variant != ''".into());
    Sql::new(
        format!(
            "SELECT variant, sum(total_clicks) AS total_clicks, sum(unique_clicks) AS unique_clicks, \
             uniqCombinedMerge(unique_ips) AS unique_ips \
             FROM clicks_variants_daily {} \
             GROUP BY variant ORDER BY total_clicks DESC, variant LIMIT 100 FORMAT JSONEachRow",
            filter.where_clause()
        ),
        filter,
    )
}

/// For a breakdown table that holds only recorded clicks: its clicks, the
/// clicks of its value `empty` (when given), and all clicks of the period.
fn recorded_totals_sql(table: &str, empty: Option<&str>, owner_id: Option<&str>, workspace_id: Option<&str>, route_id: Option<&str>, from_date: Option<&str>, to_date: Option<&str>) -> Sql {
    let filter = daily_filter(owner_id, workspace_id, route_id, from_date, to_date);
    let w = filter.where_clause();
    let empty = match empty {
        Some(column) => format!("(SELECT sumIf(total_clicks, {column} = '') FROM {table} {w})"),
        None => "0".into(),
    };
    Sql::new(
        format!(
            "SELECT (SELECT sum(total_clicks) FROM {table} {w}) AS recorded, {empty} AS empty, \
             (SELECT sum(total_clicks) FROM clicks_daily {w}) AS total FORMAT JSONEachRow"
        ),
        filter,
    )
}

/// The first day of `table`'s data, from its parts' metadata, so without
/// reading the table.
fn first_day_sql(table: &str) -> Sql {
    Sql::new(
        format!(
            "SELECT toString(min(min_date)) AS day FROM system.parts \
             WHERE database = currentDatabase() AND table = '{table}' AND active AND rows > 0 \
             FORMAT JSONEachRow"
        ),
        Filter::default(),
    )
}

/// Filters on raw clicks.
fn clickstream_filter(query: &ClickStreamQuery) -> Filter {
    let mut filter = Filter::default();
    filter
        .equals("owner_id", query.owner_id.as_deref())
        .equals("creator_id", query.creator_id.as_deref())
        .equals("route_id", query.route_id.as_deref())
        .equals("workspace_id", query.workspace_id.as_deref())
        .created(query.created_from.as_ref(), query.created_to.as_ref());
    filter
}

/// One page of raw clicks, newest first.
fn clickstream_sql(query: &ClickStreamQuery, limit: u32, offset: u32) -> Sql {
    let filter = clickstream_filter(query);
    Sql::new(
        format!(
            "SELECT id, owner_id, creator_id, route_id, workspace_id, created, dest, ip, \
             continent, country, location, os_family, os_version, user_agent_family, \
             user_agent_version, device_brand, device_family, device_model, \
             session_first, session_clicks, is_unique, is_bot \
             FROM click_stream {} ORDER BY created DESC, id DESC LIMIT {} OFFSET {} FORMAT JSONEachRow",
            filter.where_clause(),
            limit,
            offset
        ),
        filter,
    )
}

/// How many raw clicks match the query's filters.
fn clickstream_count_sql(query: &ClickStreamQuery) -> Sql {
    let filter = clickstream_filter(query);
    Sql::new(
        format!("SELECT count() AS count FROM click_stream {} FORMAT JSONEachRow", filter.where_clause()),
        filter,
    )
}

/// The rows of a JSONEachRow response that parse as `T`.
fn parse_rows<T: for<'de> Deserialize<'de>>(text: &str) -> Vec<T> {
    let mut errors = 0;
    let rows = text
        .lines()
        .filter_map(|line| match serde_json::from_str::<T>(line) {
            Ok(row) => Some(row),
            Err(e) => {
                if errors < 3 {
                    error!("Failed to parse a ClickHouse row: {e}. Line: {line}");
                }
                errors += 1;
                None
            }
        })
        .collect();
    if errors > 0 {
        warn!("Total parse errors: {errors}");
    }
    rows
}

/// ClickHouse implementation of ClickStreamStore
#[derive(Clone)]
pub struct ClickHouseClickStreamStore {
    http_client: reqwest::Client,
    url: String,
    user: String,
    password: String,
    database: String,
}

impl ClickHouseClickStreamStore {
    /// Create a new ClickHouse click stream store
    pub fn new(url: &str, user: &str, password: &str, database: &str) -> Result<Self> {
        Ok(Self {
            http_client: reqwest::Client::new(),
            url: url.to_string(),
            user: user.to_string(),
            password: password.to_string(),
            database: database.to_string(),
        })
    }

    /// Runs `sql` and returns the response body. Credentials go in headers,
    /// so they never appear in a URL or in ClickHouse's query log. A failed
    /// query is an error, not an empty result.
    async fn fetch(&self, sql: &Sql) -> Result<String> {
        let mut query: Vec<(String, &str)> = vec![
            ("database".to_string(), &self.database),
            ("query".to_string(), &sql.text),
        ];
        for (name, value) in &sql.params {
            query.push((format!("param_{name}"), value));
        }
        let response = self
            .http_client
            .get(&self.url)
            .header("X-ClickHouse-User", &self.user)
            .header("X-ClickHouse-Key", &self.password)
            .query(&query)
            .send()
            .await?;
        let status = response.status();
        let text = response.text().await?;
        if !status.is_success() {
            anyhow::bail!("ClickHouse query failed ({status}): {}", text.trim());
        }
        Ok(text)
    }

    async fn rows<T: for<'de> Deserialize<'de>>(&self, sql: &Sql) -> Result<Vec<T>> {
        Ok(parse_rows(&self.fetch(sql).await?))
    }

    /// The single row of `sql`.
    async fn one<T: for<'de> Deserialize<'de>>(&self, sql: &Sql) -> Result<T> {
        let text = self.fetch(sql).await?;
        let line = text.lines().next().ok_or_else(|| anyhow::anyhow!("no row returned"))?;
        Ok(serde_json::from_str(line)?)
    }

    /// Recorded, empty-value and all clicks for a breakdown table; see
    /// `recorded_totals_sql`.
    async fn recorded_totals(&self, sql: &Sql) -> Result<(u64, u64, u64)> {
        #[derive(Deserialize)]
        struct Totals {
            recorded: u64,
            empty: u64,
            total: u64,
        }
        let t: Totals = self.one(sql).await?;
        Ok((t.recorded, t.empty, t.total))
    }

    /// The first day of `table`'s data, or `None` while it is empty.
    async fn first_day(&self, table: &str) -> Result<Option<String>> {
        #[derive(Deserialize)]
        struct Day {
            day: String,
        }
        let Day { day } = self.one(&first_day_sql(table)).await?;
        Ok((day != "1970-01-01").then_some(day))
    }

    /// Convert ClickStreamRow to ClickStreamItem
    /// Converts nullable database fields to non-nullable model fields with defaults
    fn row_to_item(row: ClickStreamRow) -> ClickStreamItem {
        use crate::model::clickstream::{UNKNOWN, epoch_datetime};

        ClickStreamItem {
            id: row.id,
            owner_id: row.owner_id,
            creator_id: row.creator_id,
            route_id: row.route_id,
            workspace_id: row.workspace_id,
            created: row.created,
            dest: row.dest,
            ip: row.ip,
            // Convert None to "_unknown" for all string fields
            continent: row.continent.unwrap_or_else(|| UNKNOWN.to_string()),
            country: row.country.unwrap_or_else(|| UNKNOWN.to_string()),
            location: row.location.unwrap_or_else(|| UNKNOWN.to_string()),
            os_family: row.os_family.unwrap_or_else(|| UNKNOWN.to_string()),
            os_version: row.os_version.unwrap_or_else(|| UNKNOWN.to_string()),
            user_agent_family: row.user_agent_family.unwrap_or_else(|| UNKNOWN.to_string()),
            user_agent_version: row.user_agent_version.unwrap_or_else(|| UNKNOWN.to_string()),
            device_brand: row.device_brand.unwrap_or_else(|| UNKNOWN.to_string()),
            device_family: row.device_family.unwrap_or_else(|| UNKNOWN.to_string()),
            device_model: row.device_model.unwrap_or_else(|| UNKNOWN.to_string()),
            // Convert None to epoch for DateTime
            session_first: row.session_first.unwrap_or_else(epoch_datetime),
            // Convert None to 0 for numeric fields
            session_clicks: row.session_clicks.unwrap_or(0),
            is_unique: row.is_unique,
            is_bot: row.is_bot,
        }
    }
}

#[async_trait]
impl ClickStreamStore for ClickHouseClickStreamStore {
    async fn query_clickstream(&self, query: &ClickStreamQuery) -> Result<ClickStreamResponse> {
        let limit = query.limit.unwrap_or(100);
        let offset = query.offset.unwrap_or(0);

        let rows: Vec<ClickStreamRow> = self.rows(&clickstream_sql(query, limit, offset)).await?;
        let items: Vec<ClickStreamItem> = rows.into_iter().map(Self::row_to_item).collect();
        debug!("Successfully parsed {} items", items.len());

        let total = self.count_clickstream(query).await?;
        let has_more = (offset + limit as u32) < total as u32;

        Ok(ClickStreamResponse {
            items,
            total,
            offset,
            limit,
            has_more,
        })
    }

    async fn count_clickstream(&self, query: &ClickStreamQuery) -> Result<u64> {
        let text = self.fetch(&clickstream_count_sql(query)).await?;
        let result: CountRow = serde_json::from_str(text.lines().next().unwrap_or("{\"count\":0}"))?;
        Ok(result.count)
    }

    async fn get_daily_stats(&self, owner_id: Option<&str>, workspace_id: Option<&str>, route_id: Option<&str>, from_date: Option<&str>, to_date: Option<&str>) -> Result<Vec<crate::dto::clickstream_dto::DailyStatsDto>> {
        self.rows(&daily_sql(owner_id, workspace_id, route_id, from_date, to_date)).await
    }

    async fn get_hourly_stats(&self, owner_id: Option<&str>, workspace_id: Option<&str>, route_id: Option<&str>, from_hour: Option<&str>, to_hour: Option<&str>) -> Result<Vec<crate::dto::clickstream_dto::HourlyStatsDto>> {
        use crate::dto::clickstream_dto::HourlyStatsDto;

        /// ClickHouse writes `hour` as `YYYY-MM-DD HH:MM:SS`, which
        /// `DateTime<Utc>` does not parse on its own.
        #[derive(Deserialize)]
        struct HourlyRow {
            #[serde(with = "clickhouse_datetime_format")]
            hour: DateTime<Utc>,
            total_clicks: u64,
            unique_clicks: u64,
            bot_clicks: u64,
            human_clicks: u64,
            unique_ips: u64,
        }

        let rows: Vec<HourlyRow> = self.rows(&hourly_sql(owner_id, workspace_id, route_id, from_hour, to_hour)).await?;
        Ok(rows
            .into_iter()
            .map(|row| HourlyStatsDto {
                hour: row.hour,
                total_clicks: row.total_clicks,
                unique_clicks: row.unique_clicks,
                bot_clicks: row.bot_clicks,
                human_clicks: row.human_clicks,
                unique_ips: row.unique_ips,
            })
            .collect())
    }

    async fn get_geographic_stats(&self, owner_id: Option<&str>, workspace_id: Option<&str>, route_id: Option<&str>, from_date: Option<&str>, to_date: Option<&str>) -> Result<Vec<crate::dto::clickstream_dto::GeographicStatsDto>> {
        use crate::dto::clickstream_dto::GeographicStatsDto;

        #[derive(Deserialize)]
        struct GeoRow {
            country: String,
            continent: Option<String>,
            location: Option<String>,
            total_clicks: u64,
            unique_clicks: u64,
            unique_ips: u64,
        }

        let rows: Vec<GeoRow> = self.rows(&geographic_sql(owner_id, workspace_id, route_id, from_date, to_date)).await?;
        Ok(rows
            .into_iter()
            .map(|row| GeographicStatsDto {
                country: row.country,
                continent: row.continent,
                location: row.location,
                total_clicks: row.total_clicks,
                unique_clicks: row.unique_clicks,
                unique_ips: row.unique_ips,
            })
            .collect())
    }

    async fn get_device_stats(&self, owner_id: Option<&str>, workspace_id: Option<&str>, route_id: Option<&str>, from_date: Option<&str>, to_date: Option<&str>) -> Result<Vec<crate::dto::clickstream_dto::DeviceStatsDto>> {
        self.rows(&device_sql(owner_id, workspace_id, route_id, from_date, to_date)).await
    }

    async fn get_browser_stats(&self, owner_id: Option<&str>, workspace_id: Option<&str>, route_id: Option<&str>, from_date: Option<&str>, to_date: Option<&str>) -> Result<Vec<crate::dto::clickstream_dto::BrowserStatsDto>> {
        use crate::dto::clickstream_dto::BrowserStatsDto;

        #[derive(Deserialize)]
        struct BrowserRow {
            user_agent_family: String,
            user_agent_version: Option<String>,
            total_clicks: u64,
            unique_clicks: u64,
        }

        let rows: Vec<BrowserRow> = self.rows(&browser_sql(owner_id, workspace_id, route_id, from_date, to_date)).await?;
        Ok(rows
            .into_iter()
            .map(|row| BrowserStatsDto {
                user_agent_family: row.user_agent_family,
                user_agent_version: row.user_agent_version,
                total_clicks: row.total_clicks,
                unique_clicks: row.unique_clicks,
            })
            .collect())
    }

    async fn get_route_performance(&self, owner_id: Option<&str>, workspace_id: Option<&str>, route_ids: Option<&[String]>, from_date: Option<&str>, to_date: Option<&str>, limit: Option<u32>) -> Result<Vec<crate::dto::clickstream_dto::RoutePerformanceDto>> {
        self.rows(&route_performance_sql(owner_id, workspace_id, route_ids, from_date, to_date, limit)).await
    }

    async fn get_top_destinations(&self, owner_id: Option<&str>, workspace_id: Option<&str>, route_id: Option<&str>, from_date: Option<&str>, to_date: Option<&str>, limit: Option<u32>) -> Result<Vec<crate::dto::clickstream_dto::TopDestinationDto>> {
        self.rows(&top_destinations_sql(owner_id, workspace_id, route_id, from_date, to_date, limit)).await
    }

    async fn get_traffic_type_stats(&self, owner_id: Option<&str>, workspace_id: Option<&str>, route_id: Option<&str>, from_hour: Option<&str>, to_hour: Option<&str>) -> Result<Vec<crate::dto::clickstream_dto::TrafficTypeStatsDto>> {
        use crate::dto::clickstream_dto::TrafficTypeStatsDto;

        #[derive(Deserialize)]
        struct TrafficRow {
            #[serde(deserialize_with = "deserialize_uint8_as_bool")]
            is_bot: bool,
            total_clicks: u64,
            unique_ips: u64,
        }

        let rows: Vec<TrafficRow> = self.rows(&traffic_type_sql(owner_id, workspace_id, route_id, from_hour, to_hour)).await?;
        Ok(rows
            .into_iter()
            .map(|row| TrafficTypeStatsDto {
                is_bot: row.is_bot,
                total_clicks: row.total_clicks,
                unique_ips: row.unique_ips,
            })
            .collect())
    }

    async fn get_summary_stats(&self, owner_id: Option<&str>, workspace_id: Option<&str>, route_id: Option<&str>, from_date: Option<&str>, to_date: Option<&str>) -> Result<SummaryStatsDto> {
        #[derive(Deserialize)]
        struct SummaryRow {
            total_clicks: u64,
            unique_clicks: u64,
            bot_clicks: u64,
            visitors: u64,
        }
        let row: SummaryRow = self.one(&summary_sql(owner_id, workspace_id, route_id, from_date, to_date)).await?;
        Ok(SummaryStatsDto {
            total_clicks: row.total_clicks,
            unique_clicks: row.unique_clicks,
            bot_clicks: row.bot_clicks,
            human_clicks: row.total_clicks.saturating_sub(row.bot_clicks),
            visitors: row.visitors,
        })
    }

    async fn get_activity_stats(&self, owner_id: Option<&str>, workspace_id: Option<&str>, route_id: Option<&str>, from_date: Option<&str>, to_date: Option<&str>, tz: &str) -> Result<Option<Vec<ActivityCellDto>>> {
        let known: CountRow = self.one(&time_zone_sql(tz)).await?;
        if known.count == 0 {
            return Ok(None);
        }

        #[derive(Deserialize)]
        struct ActivityRow {
            weekday: u8,
            hour_of_day: u8,
            total_clicks: u64,
            unique_clicks: u64,
        }
        let rows: Vec<ActivityRow> = self.rows(&activity_sql(owner_id, workspace_id, route_id, from_date, to_date, tz)).await?;
        Ok(Some(
            rows.into_iter()
                .map(|row| ActivityCellDto {
                    weekday: row.weekday,
                    hour: row.hour_of_day,
                    total_clicks: row.total_clicks,
                    unique_clicks: row.unique_clicks,
                })
                .collect(),
        ))
    }

    async fn get_sources_stats(&self, owner_id: Option<&str>, workspace_id: Option<&str>, route_id: Option<&str>, from_date: Option<&str>, to_date: Option<&str>, limit: Option<u32>) -> Result<SourcesStatsDto> {
        const TABLE: &str = "clicks_sources_daily";
        let sources = self.rows(&sources_sql(owner_id, workspace_id, route_id, from_date, to_date, limit)).await?;
        let (recorded, _, total) = self
            .recorded_totals(&recorded_totals_sql(TABLE, None, owner_id, workspace_id, route_id, from_date, to_date))
            .await?;
        Ok(SourcesStatsDto {
            sources,
            recorded_clicks: recorded,
            not_recorded: total.saturating_sub(recorded),
            recorded_since: self.first_day(TABLE).await?,
        })
    }

    async fn get_variants_stats(&self, owner_id: Option<&str>, workspace_id: Option<&str>, route_id: Option<&str>, from_date: Option<&str>, to_date: Option<&str>) -> Result<VariantsStatsDto> {
        const TABLE: &str = "clicks_variants_daily";
        let variants = self.rows(&variants_sql(owner_id, workspace_id, route_id, from_date, to_date)).await?;
        let (recorded, no_variant, total) = self
            .recorded_totals(&recorded_totals_sql(TABLE, Some("variant"), owner_id, workspace_id, route_id, from_date, to_date))
            .await?;
        Ok(VariantsStatsDto {
            variants,
            no_variant,
            not_recorded: total.saturating_sub(recorded),
            recorded_since: self.first_day(TABLE).await?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::clickstream::ClickStreamQuery;

    // --- SQL builders (no HTTP) ---

    fn param<'a>(sql: &'a Sql, name: &str) -> Option<&'a str> {
        sql.params.iter().find(|(n, _)| n == name).map(|(_, v)| v.as_str())
    }

    #[test]
    fn filter_values_are_parameters_not_sql() {
        let hostile = "x' OR '1'='1";
        let sql = daily_sql(Some(hostile), Some("ws-1"), Some("r1"), Some("2026-12-01"), Some("2026-12-31"));
        assert!(sql.text.contains("owner_id = {owner_id:String}"), "{}", sql.text);
        assert!(sql.text.contains("workspace_id = {workspace_id:String}"), "{}", sql.text);
        assert!(sql.text.contains("route_id = {route_id:String}"), "{}", sql.text);
        assert!(sql.text.contains("date >= toDate(parseDateTimeBestEffort({from:String}))"), "{}", sql.text);
        assert!(sql.text.contains("date <= toDate(parseDateTimeBestEffort({to:String}))"), "{}", sql.text);
        for value in [hostile, "ws-1", "r1", "2026-12-01", "2026-12-31"] {
            assert!(!sql.text.contains(value), "{value} leaked into the SQL: {}", sql.text);
        }
        assert_eq!(param(&sql, "owner_id"), Some(hostile));
        assert_eq!(param(&sql, "from"), Some("2026-12-01"));
    }

    #[test]
    fn every_stats_query_reads_its_aggregate_table() {
        let f = |s: Sql| s.text;
        let w = Some("ws-1");
        assert!(f(daily_sql(None, w, None, None, None)).contains("FROM clicks_daily "));
        assert!(f(hourly_sql(None, w, None, None, None)).contains("FROM clicks_hourly "));
        assert!(f(geographic_sql(None, w, None, None, None)).contains("FROM clicks_geo_daily "));
        assert!(f(device_sql(None, w, None, None, None)).contains("FROM clicks_device_daily "));
        assert!(f(browser_sql(None, w, None, None, None)).contains("FROM clicks_browser_daily "));
        assert!(f(route_performance_sql(None, w, None, None, None, None)).contains("FROM clicks_daily "));
        assert!(f(top_destinations_sql(None, w, None, None, None, None)).contains("FROM clicks_destinations_daily "));
        assert!(f(traffic_type_sql(None, w, None, None, None)).contains("FROM clicks_hourly "));
    }

    #[test]
    fn new_breakdowns_read_their_tables_with_parameters() {
        let w = Some("ws-1");
        assert!(summary_sql(None, w, None, None, None).text.contains("uniqCombinedMerge(unique_ips) AS visitors"));
        assert!(sources_sql(None, w, None, None, None, None).text.contains("FROM clicks_sources_daily "));
        assert!(sources_sql(None, w, None, None, None, Some(10_000)).text.contains("LIMIT 100 "));
        let variants = variants_sql(None, w, Some("r1"), None, None).text;
        assert!(variants.contains("FROM clicks_variants_daily ") && variants.contains("variant != ''"), "{variants}");

        let hostile = "UTC') OR 1=1 --";
        for sql in [activity_sql(None, w, None, None, None, hostile), time_zone_sql(hostile)] {
            assert!(sql.text.contains("{tz:String}"), "{}", sql.text);
            assert!(!sql.text.contains(hostile), "the time zone leaked into the SQL: {}", sql.text);
            assert_eq!(param(&sql, "tz"), Some(hostile));
        }
        let totals = recorded_totals_sql("clicks_variants_daily", Some("variant"), None, w, None, None, None).text;
        assert!(totals.contains("FROM clicks_daily ") && totals.contains("sumIf(total_clicks, variant = '')"), "{totals}");
    }

    #[test]
    fn series_run_from_oldest_to_newest() {
        let daily = daily_sql(None, None, None, None, None).text;
        assert!(daily.contains("ORDER BY date FORMAT"), "{daily}");
        let hourly = hourly_sql(None, None, None, None, None).text;
        assert!(hourly.contains("ORDER BY hour FORMAT"), "{hourly}");
    }

    #[test]
    fn distinct_counts_are_merged_not_added() {
        for sql in [
            daily_sql(None, None, None, None, None).text,
            hourly_sql(None, None, None, None, None).text,
            geographic_sql(None, None, None, None, None).text,
            traffic_type_sql(None, None, None, None, None).text,
        ] {
            assert!(sql.contains("uniqCombinedMerge(unique_ips) AS unique_ips"), "{sql}");
            assert!(!sql.contains("sum(unique_ips)"), "{sql}");
        }
        let sql = route_performance_sql(None, None, None, None, None, None).text;
        assert!(sql.contains("uniqCombinedMerge(countries) AS countries_reached"), "{sql}");
        assert!(sql.contains("uniqCombinedMerge(device_types) AS device_types"), "{sql}");
    }

    #[test]
    fn hours_compare_as_times() {
        let sql = hourly_sql(None, Some("ws-1"), None, Some("2026-12-14T10:00:00Z"), None);
        assert!(sql.text.contains("hour >= parseDateTimeBestEffort({from:String})"), "{}", sql.text);
        assert_eq!(param(&sql, "from"), Some("2026-12-14T10:00:00Z"));
    }

    #[test]
    fn route_performance_sql_filters_by_route_ids() {
        let ids = vec!["r1".to_string(), "r'2".to_string()];
        let sql = route_performance_sql(None, Some("ws-1"), Some(&ids), Some("2026-12-01"), None, Some(5));
        assert!(sql.text.contains("route_id IN {route_ids:Array(String)}"), "{}", sql.text);
        assert_eq!(param(&sql, "route_ids"), Some(r"['r1','r\'2']"));
        assert!(sql.text.contains("LIMIT 2 "), "the limit is the number of ids: {}", sql.text);
    }

    #[test]
    fn route_performance_sql_with_no_ids_matches_nothing() {
        let sql = route_performance_sql(None, Some("ws-1"), Some(&[]), None, None, None);
        assert!(sql.text.contains("AND 0 "), "{}", sql.text);
        assert!(sql.text.contains("LIMIT 1 "), "{}", sql.text);
        assert_eq!(param(&sql, "route_ids"), None);
    }

    #[test]
    fn route_performance_sql_without_ids_keeps_its_limit() {
        let sql = route_performance_sql(None, Some("ws-1"), None, None, None, None);
        assert!(!sql.text.contains("route_id IN"), "{}", sql.text);
        assert!(sql.text.contains("LIMIT 50 "), "{}", sql.text);
        let sql = route_performance_sql(None, None, None, None, None, Some(7));
        assert!(sql.text.contains("LIMIT 7 "), "{}", sql.text);
    }

    #[test]
    fn array_param_escapes_quotes_and_backslashes() {
        assert_eq!(array_param(&["a".into(), r"b\c".into(), "d'e".into()]), r"['a','b\\c','d\'e']");
    }

    #[test]
    fn clickstream_sql_lists_newest_first_with_parameters() {
        let mut query = ClickStreamQuery::default();
        query.workspace_id = Some("ws-1".to_string());
        query.created_from = Some(DateTime::parse_from_rfc3339("2026-12-01T00:00:00Z").unwrap().with_timezone(&Utc));
        let sql = clickstream_sql(&query, 50, 100);
        assert!(sql.text.contains("ORDER BY created DESC, id DESC LIMIT 50 OFFSET 100"), "{}", sql.text);
        assert!(sql.text.contains("created >= {created_from:DateTime64(3)}"), "{}", sql.text);
        assert_eq!(param(&sql, "created_from"), Some("2026-12-01 00:00:00.000"));
        assert!(!sql.text.contains("ws-1"), "{}", sql.text);
    }

    #[test]
    fn clickstream_filters_are_empty_without_values() {
        let sql = clickstream_count_sql(&ClickStreamQuery::default());
        assert!(!sql.text.contains("WHERE"), "{}", sql.text);
        assert!(sql.params.is_empty());
    }

    #[test]
    fn test_row_to_item_converts_nulls_to_unknown_defaults() {
        use crate::model::clickstream::UNKNOWN;

        let row = ClickStreamRow {
            id: "1".to_string(),
            owner_id: "o1".to_string(),
            creator_id: "c1".to_string(),
            route_id: "r1".to_string(),
            workspace_id: "w1".to_string(),
            created: Utc::now(),
            dest: "https://example.com".to_string(),
            ip: "1.2.3.4".to_string(),
            continent: None,
            country: Some("US".to_string()),
            location: None,
            os_family: None,
            os_version: None,
            user_agent_family: None,
            user_agent_version: None,
            device_brand: None,
            device_family: None,
            device_model: None,
            session_first: None,
            session_clicks: None,
            is_unique: true,
            is_bot: false,
        };

        let item = ClickHouseClickStreamStore::row_to_item(row);
        assert_eq!(item.continent, UNKNOWN);
        assert_eq!(item.country, "US");
        assert_eq!(item.session_clicks, 0);
        assert_eq!(item.session_first, crate::model::clickstream::epoch_datetime());
    }

    // --- HTTP behavior against a mock ClickHouse server ---

    /// Distinguishes the row-fetching query from the COUNT query, since
    /// both hit the exact same URL with different `query` params.
    struct QueryContains(&'static str);
    impl wiremock::Match for QueryContains {
        fn matches(&self, request: &wiremock::Request) -> bool {
            request
                .url
                .query_pairs()
                .any(|(key, value)| key == "query" && value.contains(self.0))
        }
    }

    fn test_store(url: String) -> ClickHouseClickStreamStore {
        ClickHouseClickStreamStore::new(&url, "user", "pass", "db").unwrap()
    }

    #[tokio::test]
    async fn test_query_clickstream_parses_rows_and_computes_has_more() {
        let server = wiremock::MockServer::start().await;

        let row = r#"{"id":"1","owner_id":"o1","creator_id":"c1","route_id":"r1","workspace_id":"w1","created":"2024-01-01 00:00:00.000","dest":"https://example.com","ip":"1.2.3.4","continent":null,"country":"US","location":null,"os_family":null,"os_version":null,"user_agent_family":null,"user_agent_version":null,"device_brand":null,"device_family":null,"device_model":null,"session_first":null,"session_clicks":null,"is_unique":1,"is_bot":0}"#;

        wiremock::Mock::given(wiremock::matchers::method("GET"))
            .and(QueryContains("count()"))
            .respond_with(wiremock::ResponseTemplate::new(200).set_body_string("{\"count\":5}\n"))
            .mount(&server)
            .await;
        wiremock::Mock::given(wiremock::matchers::method("GET"))
            .and(QueryContains("SELECT id"))
            .respond_with(wiremock::ResponseTemplate::new(200).set_body_string(format!("{row}\n")))
            .mount(&server)
            .await;

        let store = test_store(server.uri());
        let mut query = ClickStreamQuery::default();
        query.limit = Some(1);
        query.offset = Some(0);

        let response = store.query_clickstream(&query).await.unwrap();
        assert_eq!(response.items.len(), 1);
        assert_eq!(response.items[0].owner_id, "o1");
        assert_eq!(response.total, 5);
        assert!(response.has_more, "offset(0) + limit(1) < total(5)");
    }

    #[tokio::test]
    async fn test_query_clickstream_skips_malformed_rows() {
        let server = wiremock::MockServer::start().await;

        wiremock::Mock::given(wiremock::matchers::method("GET"))
            .and(QueryContains("count()"))
            .respond_with(wiremock::ResponseTemplate::new(200).set_body_string("{\"count\":0}\n"))
            .mount(&server)
            .await;
        wiremock::Mock::given(wiremock::matchers::method("GET"))
            .and(QueryContains("SELECT id"))
            .respond_with(wiremock::ResponseTemplate::new(200).set_body_string("not valid json\n"))
            .mount(&server)
            .await;

        let store = test_store(server.uri());
        let response = store.query_clickstream(&ClickStreamQuery::default()).await.unwrap();
        assert!(response.items.is_empty());
        assert!(!response.has_more);
    }

    #[tokio::test]
    async fn test_count_clickstream_returns_count() {
        let server = wiremock::MockServer::start().await;
        wiremock::Mock::given(wiremock::matchers::method("GET"))
            .respond_with(wiremock::ResponseTemplate::new(200).set_body_string("{\"count\":42}\n"))
            .mount(&server)
            .await;

        let store = test_store(server.uri());
        let count = store.count_clickstream(&ClickStreamQuery::default()).await.unwrap();
        assert_eq!(count, 42);
    }

    #[tokio::test]
    async fn credentials_go_in_headers_and_values_in_parameters() {
        let server = wiremock::MockServer::start().await;
        wiremock::Mock::given(wiremock::matchers::method("GET"))
            .and(wiremock::matchers::header("X-ClickHouse-User", "user"))
            .and(wiremock::matchers::header("X-ClickHouse-Key", "pass"))
            .and(wiremock::matchers::query_param("param_workspace_id", "ws-1"))
            .respond_with(wiremock::ResponseTemplate::new(200).set_body_string(""))
            .expect(1)
            .mount(&server)
            .await;

        let store = test_store(server.uri());
        store.get_daily_stats(None, Some("ws-1"), None, None, None).await.unwrap();
        let requests = server.received_requests().await.unwrap();
        assert!(requests.iter().all(|r| !r.url.query().unwrap_or("").contains("password")));
    }

    #[tokio::test]
    async fn a_failed_query_is_an_error_not_an_empty_result() {
        let server = wiremock::MockServer::start().await;
        wiremock::Mock::given(wiremock::matchers::method("GET"))
            .respond_with(wiremock::ResponseTemplate::new(404).set_body_string("Code: 60. DB::Exception: Unknown table"))
            .mount(&server)
            .await;

        let store = test_store(server.uri());
        let error = store.get_daily_stats(None, Some("ws-1"), None, None, None).await.unwrap_err();
        assert!(error.to_string().contains("Unknown table"), "{error}");
    }

    #[tokio::test]
    async fn hourly_rows_parse_clickhouse_times() {
        let server = wiremock::MockServer::start().await;
        let row = r#"{"hour":"2026-12-15 08:00:00","total_clicks":3,"unique_clicks":1,"bot_clicks":1,"human_clicks":2,"unique_ips":2}"#;
        wiremock::Mock::given(wiremock::matchers::method("GET"))
            .respond_with(wiremock::ResponseTemplate::new(200).set_body_string(format!("{row}\n")))
            .mount(&server)
            .await;

        let store = test_store(server.uri());
        let stats = store.get_hourly_stats(None, Some("ws-1"), None, None, None).await.unwrap();
        assert_eq!(stats.len(), 1);
        assert_eq!(stats[0].hour.to_rfc3339(), "2026-12-15T08:00:00+00:00");
        assert_eq!(stats[0].human_clicks, 2);
    }
}
