//! ClickStream controller for analytics data.

use std::collections::HashMap;

use chrono::NaiveDate;
use salvo::oapi::ToSchema;
use salvo::prelude::*;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::domain::entities::ApiError;
use crate::application::services::{AnalyticsAccess, ClickScope};
use crate::domain::traits::RouteInfo;
use crate::infrastructure::http_clients::{
    BrowserStats, DailyStats, DeviceStats,
    GeographicStats, HourlyStats, RoutePerformance,
    TopDestination, TopRoute, TrafficTypeStats,
    ActivityCell, SourcesStats, StatsScope, SummaryStats, VariantsStats,
};

/// ClickStream event DTO for the dashboard.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ClickStreamEventDto {
    pub id: String,
    pub owner_id: Option<String>,
    pub creator_id: Option<String>,
    pub route_id: Option<String>,
    pub route_name: Option<String>,
    pub route_domain_name: Option<String>,
    pub workspace_id: Option<String>,
    pub created: String,
    pub dest: Option<String>,
    pub ip: Option<String>,
    pub continent: Option<String>,
    pub country: Option<String>,
    pub location: Option<String>,
    pub os_family: Option<String>,
    pub os_version: Option<String>,
    pub user_agent_family: Option<String>,
    pub user_agent_version: Option<String>,
    pub device_brand: Option<String>,
    pub device_family: Option<String>,
    pub device_model: Option<String>,
    pub session_first: Option<String>,
    pub session_clicks: Option<i64>,
    pub is_unique: Option<bool>,
    pub is_bot: Option<bool>,
}

use crate::presentation::middleware::{
    date_param, render_error, render_success, state_and_scope, time_param, AppState,
};

use super::cors_preflight;

/// Analytics access checks and the `monthly_clicks` gate, shared with the MCP tools.
fn analytics_access(app_state: &AppState) -> AnalyticsAccess {
    AnalyticsAccess::new(
        app_state.route_repo.clone(),
        app_state.workspace_repo.clone(),
        app_state.entitlement_service.clone(),
    )
}

type Bound<T> = Result<Option<T>, ApiError>;

/// A request's `from` and `to`, read as dates or as times.
fn period<T>(req: &Request, read: fn(&Request, &str) -> Bound<T>) -> Result<(Option<T>, Option<T>), ApiError> {
    Ok((read(req, "from")?, read(req, "to")?))
}

/// The app state, which clicks to count, and the request's period.
type Checked<'a, T> = (&'a AppState, ClickScope, Option<T>, Option<T>);

/// Reads `route_id`, `from` and `to`, and checks that the caller may see the
/// workspace's statistics and that the route is in it. Renders the error and
/// returns `None` when a check fails.
async fn checked<'a, T>(
    req: &Request,
    depot: &'a Depot,
    res: &mut Response,
    read: fn(&Request, &str) -> Bound<T>,
) -> Option<Checked<'a, T>> {
    let (app_state, scope) = state_and_scope(depot, res)?;
    let result = async {
        let (from, to) = period(req, read)?;
        let route_id: Option<String> = req.query("route_id");
        let clicks =
            analytics_access(app_state).scope(&scope.user_id, scope.workspace_id, route_id.as_deref()).await?;
        Ok((app_state, clicks, from, to))
    };
    match result.await {
        Ok(checked) => Some(checked),
        Err(e) => {
            render_error(res, e);
            None
        }
    }
}

fn days(clicks: &ClickScope, from_date: Option<NaiveDate>, to_date: Option<NaiveDate>) -> StatsScope<'_> {
    StatsScope { owner_id: None, workspace_id: clicks.workspace_id(), route_id: clicks.route_id(), from_date, to_date }
}

fn respond<T: Serialize + Send>(res: &mut Response, result: anyhow::Result<T>) {
    match result {
        Ok(stats) => render_success(res, stats),
        Err(e) => render_error(res, ApiError::external_service(e.to_string())),
    }
}

/// Single clicks.
pub fn clickstream_controller() -> Router {
    Router::with_path("clickstream")
        .options(cors_preflight)
        // Raw clickstream data
        .get(get_clickstream)
}

/// Counted figures, at `stats`: totals, days, countries, devices and more.
pub fn stats_controller() -> Router {
    Router::with_path("stats")
        .options(cors_preflight)
        .get(get_stats)
        .push(
            Router::with_path("daily")
                .get(get_daily_stats)
                .options(cors_preflight),
        )
        .push(
            Router::with_path("hourly")
                .get(get_hourly_stats)
                .options(cors_preflight),
        )
        .push(
            Router::with_path("geographic")
                .get(get_geographic_stats)
                .options(cors_preflight),
        )
        .push(
            Router::with_path("devices")
                .get(get_device_stats)
                .options(cors_preflight),
        )
        .push(
            Router::with_path("browsers")
                .get(get_browser_stats)
                .options(cors_preflight),
        )
        .push(
            Router::with_path("route-performance")
                .get(get_route_performance)
                .options(cors_preflight),
        )
        .push(
            Router::with_path("top-destinations")
                .get(get_top_destinations)
                .options(cors_preflight),
        )
        .push(
            Router::with_path("traffic-types")
                .get(get_traffic_type_stats)
                .options(cors_preflight),
        )
        .push(Router::with_path("top-routes").get(get_top_routes).options(cors_preflight))
        .push(Router::with_path("summary").get(get_summary_stats).options(cors_preflight))
        .push(Router::with_path("activity").get(get_activity_stats).options(cors_preflight))
        .push(Router::with_path("sources").get(get_sources_stats).options(cors_preflight))
        .push(Router::with_path("variants").get(get_variants_stats).options(cors_preflight))
}

/// Get the totals of a whole period.
#[endpoint(
    operation_id = "get_summary_stats",
    summary = "Get period totals",
    description = "Clicks, sessions (unique clicks), bot and human clicks, and visitors: distinct IPs counted once across the whole period",
    tags("ClickStream"),
    parameters(
        ("workspace_id" = String, Path, description = "Workspace ID"),
        ("route_id" = Option<String>, Query, description = "Only this route of the workspace, with its clicks from before it was moved there"),
        ("from" = Option<String>, Query, description = "First day (YYYY-MM-DD, UTC)"),
        ("to" = Option<String>, Query, description = "Last day, inclusive (YYYY-MM-DD, UTC)")
    ),
    responses((status_code = 200, description = "Period totals", body = SummaryStats))
)]
pub async fn get_summary_stats(req: &mut Request, depot: &mut Depot, res: &mut Response) {
    let Some((app_state, clicks, from, to)) = checked(req, depot, res, date_param).await else { return };
    respond(res, app_state.click_aggregator.get_summary_stats(days(&clicks, from, to)).await);
}

/// Get clicks by weekday and hour of day.
#[endpoint(
    operation_id = "get_activity_stats",
    summary = "Get clicks by weekday and hour",
    description = "Clicks per weekday (1 = Monday) and hour of day, in the given time zone",
    tags("ClickStream"),
    parameters(
        ("workspace_id" = String, Path, description = "Workspace ID"),
        ("route_id" = Option<String>, Query, description = "Only this route of the workspace, with its clicks from before it was moved there"),
        ("from" = Option<String>, Query, description = "First day (YYYY-MM-DD, UTC)"),
        ("to" = Option<String>, Query, description = "Last day, inclusive (YYYY-MM-DD, UTC)"),
        ("tz" = Option<String>, Query, description = "IANA time zone, such as Europe/Kyiv (default UTC)")
    ),
    responses(
        (status_code = 200, description = "Clicks per weekday and hour", body = Vec<ActivityCell>),
        (status_code = 400, description = "Unknown time zone")
    )
)]
pub async fn get_activity_stats(req: &mut Request, depot: &mut Depot, res: &mut Response) {
    let tz: String = req.query("tz").unwrap_or_else(|| "UTC".to_string());
    let Some((app_state, clicks, from, to)) = checked(req, depot, res, date_param).await else { return };
    match app_state.click_aggregator.get_activity_stats(days(&clicks, from, to), &tz).await {
        Ok(Some(cells)) => render_success(res, cells),
        Ok(None) => render_error(res, ApiError::validation(format!("Unknown time zone: {tz}"))),
        Err(e) => render_error(res, ApiError::external_service(e.to_string())),
    }
}

/// Get clicks by traffic source.
#[endpoint(
    operation_id = "get_sources_stats",
    summary = "Get clicks by traffic source",
    description = "The largest traffic sources: app:<slug> for an in-app browser, _direct, or a referrer host. Clicks made before sources were recorded are counted apart.",
    tags("ClickStream"),
    parameters(
        ("workspace_id" = String, Path, description = "Workspace ID"),
        ("route_id" = Option<String>, Query, description = "Only this route of the workspace, with its clicks from before it was moved there"),
        ("from" = Option<String>, Query, description = "First day (YYYY-MM-DD, UTC)"),
        ("to" = Option<String>, Query, description = "Last day, inclusive (YYYY-MM-DD, UTC)"),
        ("limit" = Option<u32>, Query, description = "Number of sources to list (default 10, at most 100)")
    ),
    responses((status_code = 200, description = "Clicks by traffic source", body = SourcesStats))
)]
pub async fn get_sources_stats(req: &mut Request, depot: &mut Depot, res: &mut Response) {
    let limit: Option<u32> = req.query("limit");
    let Some((app_state, clicks, from, to)) = checked(req, depot, res, date_param).await else { return };
    respond(res, app_state.click_aggregator.get_sources_stats(days(&clicks, from, to), limit).await);
}

/// Get clicks by variant of conditional routes.
#[endpoint(
    operation_id = "get_variants_stats",
    summary = "Get clicks by variant",
    description = "Clicks per variant (the key of the rule that matched, or _default) of conditional routes",
    tags("ClickStream"),
    parameters(
        ("workspace_id" = String, Path, description = "Workspace ID"),
        ("route_id" = Option<String>, Query, description = "Only this route of the workspace, with its clicks from before it was moved there"),
        ("from" = Option<String>, Query, description = "First day (YYYY-MM-DD, UTC)"),
        ("to" = Option<String>, Query, description = "Last day, inclusive (YYYY-MM-DD, UTC)")
    ),
    responses((status_code = 200, description = "Clicks by variant", body = VariantsStats))
)]
pub async fn get_variants_stats(req: &mut Request, depot: &mut Depot, res: &mut Response) {
    let Some((app_state, clicks, from, to)) = checked(req, depot, res, date_param).await else { return };
    respond(res, app_state.click_aggregator.get_variants_stats(days(&clicks, from, to)).await);
}

// ============================================================================
// Raw clickstream data endpoint
// ============================================================================

/// Get raw clickstream data.
#[endpoint(
    operation_id = "get_clickstream",
    summary = "Get clickstream data",
    description = "Get raw click events with optional filtering",
    tags("ClickStream"),
    parameters(
        ("workspace_id" = String, Path, description = "Workspace ID"),
        ("creator_id" = Option<String>, Query, description = "Filter by creator ID"),
        ("route_id" = Option<String>, Query, description = "Only this route of the workspace, with its clicks from before it was moved there"),
        ("from" = Option<String>, Query, description = "Start date (ISO 8601)"),
        ("to" = Option<String>, Query, description = "End date (ISO 8601)"),
        ("limit" = Option<u32>, Query, description = "Maximum results (default: 100)"),
        ("offset" = Option<u32>, Query, description = "Offset for pagination")
    ),
    responses(
        (status_code = 200, description = "Clickstream data", body = Vec<ClickStreamEventDto>)
    )
)]
pub async fn get_clickstream(req: &mut Request, depot: &mut Depot, res: &mut Response) {
    let creator_id: Option<String> = req.query("creator_id");
    let limit: Option<u32> = req.query("limit");
    let offset: Option<u32> = req.query("offset");
    let Some((app_state, clicks, from, to)) = checked(req, depot, res, time_param).await else { return };
    let data = match app_state
        .click_aggregator
        .get_clickstream(
            None,
            creator_id.as_deref(),
            clicks.route_id(),
            clicks.workspace_id(),
            from,
            to,
            limit,
            offset,
        )
        .await
    {
        Ok(data) => data,
        Err(e) => {
            render_error(res, ApiError::external_service(e.to_string()));
            return;
        }
    };

    // Collect unique route IDs for enrichment
    let route_ids: Vec<Uuid> = data
        .items
        .iter()
        .filter_map(|item| item.route_id.as_ref())
        .filter_map(|id| Uuid::parse_str(id).ok())
        .collect::<std::collections::HashSet<_>>()
        .into_iter()
        .collect();

    // Fetch route info in a single query
    let route_info_map: HashMap<Uuid, RouteInfo> = match app_state
        .route_repo
        .get_route_info_by_ids(&route_ids)
        .await
    {
        Ok(infos) => infos.into_iter().map(|info| (info.id, info)).collect(),
        Err(_) => HashMap::new(), // Continue without enrichment if query fails
    };

    // Convert and enrich events
    let events: Vec<ClickStreamEventDto> = data
        .items
        .into_iter()
        .map(|item| {
            let route_info = item
                .route_id
                .as_ref()
                .and_then(|id| Uuid::parse_str(id).ok())
                .and_then(|id| route_info_map.get(&id));

            ClickStreamEventDto {
                id: item.id,
                owner_id: item.owner_id,
                creator_id: item.creator_id,
                route_id: item.route_id,
                route_name: route_info.map(|r| r.link.clone()),
                route_domain_name: route_info.and_then(|r| r.domain_name.clone()),
                workspace_id: item.workspace_id,
                created: item.created,
                dest: item.dest,
                ip: item.ip,
                continent: item.continent,
                country: item.country,
                location: item.location,
                os_family: item.os_family,
                os_version: item.os_version,
                user_agent_family: item.user_agent_family,
                user_agent_version: item.user_agent_version,
                device_brand: item.device_brand,
                device_family: item.device_family,
                device_model: item.device_model,
                session_first: item.session_first,
                session_clicks: item.session_clicks,
                is_unique: item.is_unique,
                is_bot: item.is_bot,
            }
        })
        .collect();

    render_success(res, events)
}

// ============================================================================
// Stats endpoints (matching click-aggregator-api)
// ============================================================================

/// Country count for stats.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct CountryCount {
    pub country: String,
    pub count: i64,
}

/// Device count for stats.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct DeviceCount {
    pub device: String,
    pub count: i64,
}

/// Click trend for stats.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ClickTrend {
    pub date: String,
    pub clicks: i64,
}

/// Combined stats response.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[salvo(schema(name = "CombinedStats"))]
pub struct CombinedStats {
    pub total_clicks: i64,
    pub unique_clicks: i64,
    pub bot_clicks: i64,
    pub top_countries: Vec<CountryCount>,
    pub top_devices: Vec<DeviceCount>,
    pub click_trends: Vec<ClickTrend>,
}

/// Get combined statistics.
#[endpoint(
    operation_id = "get_stats",
    summary = "Get combined statistics",
    description = "Get aggregated click statistics for a date range",
    tags("ClickStream"),
    parameters(
        ("workspace_id" = String, Path, description = "Workspace ID"),
        ("route_id" = Option<String>, Query, description = "Only this route of the workspace, with its clicks from before it was moved there"),
        ("from" = Option<String>, Query, description = "Start date (ISO 8601)"),
        ("to" = Option<String>, Query, description = "End date (ISO 8601)")
    ),
    responses(
        (status_code = 200, description = "Combined statistics", body = CombinedStats)
    )
)]
pub async fn get_stats(req: &mut Request, depot: &mut Depot, res: &mut Response) {
    let Some((app_state, clicks, from, to)) = checked(req, depot, res, date_param).await else { return };
    // Fetch all data concurrently
    let (daily_result, geo_result, device_result) = tokio::join!(
        app_state.click_aggregator.get_daily_stats(
            None,
            clicks.workspace_id(),
            clicks.route_id(),
            from,
            to
        ),
        app_state.click_aggregator.get_geographic_stats(
            None,
            clicks.workspace_id(),
            clicks.route_id(),
            from,
            to
        ),
        app_state.click_aggregator.get_device_stats(
            None,
            clicks.workspace_id(),
            clicks.route_id(),
            from,
            to
        )
    );

    let daily_stats = match daily_result {
        Ok(stats) => stats,
        Err(e) => {
            render_error(res, ApiError::external_service(e.to_string()));
            return;
        }
    };

    let geo_stats = geo_result.unwrap_or_default();
    let device_stats = device_result.unwrap_or_default();

    // Aggregate daily stats
    let total_clicks: i64 = daily_stats.iter().map(|s| s.total_clicks).sum();
    let unique_clicks: i64 = daily_stats.iter().map(|s| s.unique_clicks).sum();
    let bot_clicks: i64 = daily_stats.iter().map(|s| s.bot_clicks).sum();

    // Build top countries (limit to 10)
    let mut top_countries: Vec<CountryCount> = geo_stats
        .into_iter()
        .map(|g| CountryCount {
            country: g.country.unwrap_or_else(|| "Unknown".to_string()),
            count: g.total_clicks,
        })
        .collect();
    top_countries.sort_by(|a, b| b.count.cmp(&a.count));
    top_countries.truncate(10);

    // Build top devices (limit to 10)
    let mut top_devices: Vec<DeviceCount> = device_stats
        .into_iter()
        .map(|d| DeviceCount {
            device: d.device_family.unwrap_or_else(|| "Unknown".to_string()),
            count: d.total_clicks,
        })
        .collect();
    top_devices.sort_by(|a, b| b.count.cmp(&a.count));
    top_devices.truncate(10);

    // Build click trends from daily stats
    let click_trends: Vec<ClickTrend> = daily_stats
        .into_iter()
        .map(|d| ClickTrend {
            date: d.date,
            clicks: d.total_clicks,
        })
        .collect();

    let combined = CombinedStats {
        total_clicks,
        unique_clicks,
        bot_clicks,
        top_countries,
        top_devices,
        click_trends,
    };

    render_success(res, combined)
}

/// Get daily statistics.
#[endpoint(
    operation_id = "get_daily_stats",
    summary = "Get daily statistics",
    description = "Get daily aggregated click statistics",
    tags("ClickStream"),
    parameters(
        ("workspace_id" = String, Path, description = "Workspace ID"),
        ("route_id" = Option<String>, Query, description = "Only this route of the workspace, with its clicks from before it was moved there"),
        ("from" = Option<String>, Query, description = "First day (YYYY-MM-DD, UTC)"),
        ("to" = Option<String>, Query, description = "Last day, inclusive (YYYY-MM-DD, UTC)")
    ),
    responses(
        (status_code = 200, description = "Daily statistics", body = Vec<DailyStats>)
    )
)]
pub async fn get_daily_stats(req: &mut Request, depot: &mut Depot, res: &mut Response) {
    let Some((app_state, clicks, from, to)) = checked(req, depot, res, date_param).await else { return };
    respond(res, app_state.click_aggregator.get_daily_stats(None, clicks.workspace_id(), clicks.route_id(), from, to).await);
}

/// Get hourly statistics.
#[endpoint(
    operation_id = "get_hourly_stats",
    summary = "Get hourly statistics",
    description = "Get hourly aggregated click statistics",
    tags("ClickStream"),
    parameters(
        ("workspace_id" = String, Path, description = "Workspace ID"),
        ("route_id" = Option<String>, Query, description = "Only this route of the workspace, with its clicks from before it was moved there"),
        ("from" = Option<String>, Query, description = "First hour (RFC 3339 time)"),
        ("to" = Option<String>, Query, description = "Last hour (RFC 3339 time)")
    ),
    responses(
        (status_code = 200, description = "Hourly statistics", body = Vec<HourlyStats>)
    )
)]
pub async fn get_hourly_stats(req: &mut Request, depot: &mut Depot, res: &mut Response) {
    let Some((app_state, clicks, from, to)) = checked(req, depot, res, time_param).await else { return };
    respond(res, app_state.click_aggregator.get_hourly_stats(None, clicks.workspace_id(), clicks.route_id(), from, to).await);
}

/// Get geographic statistics.
#[endpoint(
    operation_id = "get_geographic_stats",
    summary = "Get geographic statistics",
    description = "Get click statistics by geographic location",
    tags("ClickStream"),
    parameters(
        ("workspace_id" = String, Path, description = "Workspace ID"),
        ("route_id" = Option<String>, Query, description = "Only this route of the workspace, with its clicks from before it was moved there"),
        ("from" = Option<String>, Query, description = "First day (YYYY-MM-DD, UTC)"),
        ("to" = Option<String>, Query, description = "Last day, inclusive (YYYY-MM-DD, UTC)")
    ),
    responses(
        (status_code = 200, description = "Geographic statistics", body = Vec<GeographicStats>)
    )
)]
pub async fn get_geographic_stats(req: &mut Request, depot: &mut Depot, res: &mut Response) {
    let Some((app_state, clicks, from, to)) = checked(req, depot, res, date_param).await else { return };
    respond(res, app_state.click_aggregator.get_geographic_stats(None, clicks.workspace_id(), clicks.route_id(), from, to).await);
}

/// Get device statistics.
#[endpoint(
    operation_id = "get_device_stats",
    summary = "Get device statistics",
    description = "Get click statistics by device type",
    tags("ClickStream"),
    parameters(
        ("workspace_id" = String, Path, description = "Workspace ID"),
        ("route_id" = Option<String>, Query, description = "Only this route of the workspace, with its clicks from before it was moved there"),
        ("from" = Option<String>, Query, description = "First day (YYYY-MM-DD, UTC)"),
        ("to" = Option<String>, Query, description = "Last day, inclusive (YYYY-MM-DD, UTC)")
    ),
    responses(
        (status_code = 200, description = "Device statistics", body = Vec<DeviceStats>)
    )
)]
pub async fn get_device_stats(req: &mut Request, depot: &mut Depot, res: &mut Response) {
    let Some((app_state, clicks, from, to)) = checked(req, depot, res, date_param).await else { return };
    respond(res, app_state.click_aggregator.get_device_stats(None, clicks.workspace_id(), clicks.route_id(), from, to).await);
}

/// Get browser statistics.
#[endpoint(
    operation_id = "get_browser_stats",
    summary = "Get browser statistics",
    description = "Get click statistics by browser/user agent",
    tags("ClickStream"),
    parameters(
        ("workspace_id" = String, Path, description = "Workspace ID"),
        ("route_id" = Option<String>, Query, description = "Only this route of the workspace, with its clicks from before it was moved there"),
        ("from" = Option<String>, Query, description = "First day (YYYY-MM-DD, UTC)"),
        ("to" = Option<String>, Query, description = "Last day, inclusive (YYYY-MM-DD, UTC)")
    ),
    responses(
        (status_code = 200, description = "Browser statistics", body = Vec<BrowserStats>)
    )
)]
pub async fn get_browser_stats(req: &mut Request, depot: &mut Depot, res: &mut Response) {
    let Some((app_state, clicks, from, to)) = checked(req, depot, res, date_param).await else { return };
    respond(res, app_state.click_aggregator.get_browser_stats(None, clicks.workspace_id(), clicks.route_id(), from, to).await);
}

/// Get route performance statistics.
#[endpoint(
    operation_id = "get_route_performance",
    summary = "Get route performance",
    description = "Get performance metrics for routes",
    tags("ClickStream"),
    parameters(
        ("workspace_id" = String, Path, description = "Workspace ID"),
        ("from" = Option<String>, Query, description = "First day (YYYY-MM-DD, UTC)"),
        ("to" = Option<String>, Query, description = "Last day, inclusive (YYYY-MM-DD, UTC)"),
        ("limit" = Option<u32>, Query, description = "Maximum results (default: 50)")
    ),
    responses(
        (status_code = 200, description = "Route performance", body = Vec<RoutePerformance>)
    )
)]
pub async fn get_route_performance(req: &mut Request, depot: &mut Depot, res: &mut Response) {
    let limit: Option<u32> = req.query("limit");
    let Some((app_state, clicks, from, to)) = checked(req, depot, res, date_param).await else { return };
    let stats = match app_state
        .click_aggregator
        .get_route_performance(None, clicks.workspace_id(), None, from, to, limit)
        .await
    {
        Ok(stats) => stats,
        Err(e) => {
            render_error(res, ApiError::external_service(e.to_string()));
            return;
        }
    };

    // Collect unique route IDs for enrichment
    let route_ids: Vec<Uuid> = stats
        .iter()
        .filter_map(|s| Uuid::parse_str(&s.route_id).ok())
        .collect::<std::collections::HashSet<_>>()
        .into_iter()
        .collect();

    // Fetch route info in a single query
    let route_info_map: HashMap<Uuid, RouteInfo> = match app_state
        .route_repo
        .get_route_info_by_ids(&route_ids)
        .await
    {
        Ok(infos) => infos.into_iter().map(|info| (info.id, info)).collect(),
        Err(_) => HashMap::new(), // Continue without enrichment if query fails
    };

    let stats: Vec<RoutePerformance> = stats
        .into_iter()
        .map(|mut s| {
            if let Some(info) = Uuid::parse_str(&s.route_id)
                .ok()
                .and_then(|id| route_info_map.get(&id))
            {
                s.route_name = Some(info.link.clone());
                s.route_domain_name = info.domain_name.clone();
            }
            s
        })
        .collect();

    render_success(res, stats)
}

/// Get top destinations.
#[endpoint(
    operation_id = "get_top_destinations",
    summary = "Get top destinations",
    description = "Get most clicked destination URLs",
    tags("ClickStream"),
    parameters(
        ("workspace_id" = String, Path, description = "Workspace ID"),
        ("route_id" = Option<String>, Query, description = "Only this route of the workspace, with its clicks from before it was moved there"),
        ("from" = Option<String>, Query, description = "First day (YYYY-MM-DD, UTC)"),
        ("to" = Option<String>, Query, description = "Last day, inclusive (YYYY-MM-DD, UTC)"),
        ("limit" = Option<u32>, Query, description = "Maximum results (default: 20)")
    ),
    responses(
        (status_code = 200, description = "Top destinations", body = Vec<TopDestination>)
    )
)]
pub async fn get_top_destinations(req: &mut Request, depot: &mut Depot, res: &mut Response) {
    let limit: Option<u32> = req.query("limit");
    let Some((app_state, clicks, from, to)) = checked(req, depot, res, date_param).await else { return };
    let top = app_state.click_aggregator.get_top_destinations(None, clicks.workspace_id(), clicks.route_id(), from, to, limit);
    respond(res, top.await);
}

/// Get traffic type statistics.
#[endpoint(
    operation_id = "get_traffic_type_stats",
    summary = "Get traffic type statistics",
    description = "Get bot vs human traffic breakdown",
    tags("ClickStream"),
    parameters(
        ("workspace_id" = String, Path, description = "Workspace ID"),
        ("route_id" = Option<String>, Query, description = "Only this route of the workspace, with its clicks from before it was moved there"),
        ("from" = Option<String>, Query, description = "First hour (RFC 3339 time)"),
        ("to" = Option<String>, Query, description = "Last hour (RFC 3339 time)")
    ),
    responses(
        (status_code = 200, description = "Traffic type statistics", body = Vec<TrafficTypeStats>)
    )
)]
pub async fn get_traffic_type_stats(req: &mut Request, depot: &mut Depot, res: &mut Response) {
    let Some((app_state, clicks, from, to)) = checked(req, depot, res, time_param).await else { return };
    respond(res, app_state.click_aggregator.get_traffic_type_stats(None, clicks.workspace_id(), clicks.route_id(), from, to).await);
}

/// Most route ids one top-routes request may name.
const MAX_TOP_ROUTE_IDS: usize = 100;

/// Parses the comma-separated `route_ids` filter of the top routes.
fn parse_top_route_ids(raw: Option<&str>) -> Result<Option<Vec<Uuid>>, ApiError> {
    let Some(raw) = raw else { return Ok(None) };
    let ids = raw
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(Uuid::parse_str)
        .collect::<Result<Vec<_>, _>>()
        .map_err(|_| ApiError::validation("route_ids must be comma-separated route IDs"))?;
    if ids.len() > MAX_TOP_ROUTE_IDS {
        return Err(ApiError::validation(format!("At most {MAX_TOP_ROUTE_IDS} route_ids")));
    }
    Ok(Some(ids))
}

/// Get a workspace's most clicked routes.
#[endpoint(
    operation_id = "get_top_routes",
    summary = "Get top routes",
    description = "Get the most clicked routes of a workspace",
    tags("ClickStream"),
    parameters(
        ("workspace_id" = String, Path, description = "Workspace ID"),
        ("route_ids" = Option<String>, Query, description = "Only these routes: comma-separated route IDs, at most 100. Routes without clicks in the period are absent; limit is ignored"),
        ("from" = Option<String>, Query, description = "First day (YYYY-MM-DD, UTC)"),
        ("to" = Option<String>, Query, description = "Last day, inclusive (YYYY-MM-DD, UTC)"),
        ("limit" = Option<u32>, Query, description = "Maximum results")
    ),
    responses(
        (status_code = 200, description = "Top routes", body = Vec<TopRoute>),
        (status_code = 400, description = "Invalid route_ids"),
        (status_code = 404, description = "One of route_ids is not in this workspace")
    )
)]
pub async fn get_top_routes(req: &mut Request, depot: &mut Depot, res: &mut Response) {
    let Some((app_state, scope)) = state_and_scope(depot, res) else { return };
    let result = async {
        let route_ids = parse_top_route_ids(req.query::<String>("route_ids").as_deref())?;
        let (from, to) = period(req, date_param)?;
        let access = analytics_access(app_state);
        access.authorize_workspace(&scope.user_id, scope.workspace_id).await?;
        let workspace = scope.workspace_id.to_string();
        // Named routes are counted by route alone, like a single one. Without
        // any, that would be everyone's clicks.
        let workspace = match &route_ids {
            Some(ids) if ids.is_empty() => return Ok(vec![]),
            Some(ids) => {
                access.require_routes_in(scope.workspace_id, ids).await?;
                None
            }
            None => Some(workspace.as_str()),
        };
        app_state
            .click_aggregator
            .get_top_routes(workspace, route_ids.as_deref(), from, to, req.query("limit"))
            .await
            .map_err(|e| ApiError::external_service(e.to_string()))
    };
    match result.await {
        Ok(routes) => render_success(res, routes),
        Err(e) => render_error(res, e),
    }
}

#[cfg(test)]
mod top_routes_tests {
    use super::*;
    use crate::presentation::mcp::test_world::{as_user, World, ME};
    use wiremock::matchers::{path, query_param, query_param_is_missing};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    #[test]
    fn absent_route_ids_keep_todays_behaviour() {
        assert_eq!(parse_top_route_ids(None).unwrap(), None);
    }

    #[test]
    fn route_ids_are_parsed() {
        let (a, b) = (Uuid::new_v4(), Uuid::new_v4());
        assert_eq!(parse_top_route_ids(Some(&format!("{a}, {b}"))).unwrap(), Some(vec![a, b]));
    }

    #[test]
    fn more_than_100_route_ids_is_a_validation_error() {
        let many = (0..=MAX_TOP_ROUTE_IDS).map(|_| Uuid::new_v4().to_string()).collect::<Vec<_>>().join(",");
        assert_eq!(parse_top_route_ids(Some(&many)).unwrap_err().status_code(), 400);
        assert_eq!(parse_top_route_ids(Some("nope")).unwrap_err().status_code(), 400);
    }

    #[tokio::test]
    async fn top_routes_take_the_same_filters_as_other_statistics() {
        let world = World::default();
        let server = MockServer::start().await;
        let route = world.my_link.id.to_string();
        Mock::given(path("/v1/stats/route-performance"))
            .and(query_param_is_missing("workspace_id"))
            .and(query_param_is_missing("owner_id"))
            .and(query_param("route_ids", &route))
            .and(query_param("from_date", "2026-12-01"))
            .and(query_param("to_date", "2026-12-08"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!([{
                "route_id": route, "route_name": "spring", "route_domain_name": null, "total_clicks": 42,
                "unique_visitors": 1, "bot_clicks": 0, "human_clicks": 42, "countries_reached": 1, "device_types": 1,
            }])))
            .mount(&server)
            .await;
        let api = world.api(&server).await;
        let period = format!("route_ids={route}&from=2026-12-01&to=2026-12-08");
        let url = format!("/api/v1/workspaces/{}/stats/top-routes?{period}", world.personal.id);
        let body = api.get(&url, &as_user(ME)).await.expect(200);
        assert_eq!(body, serde_json::json!([{ "route_id": route, "link": "spring", "clicks": 42 }]));
        api.get(&url, &as_user("stranger")).await.refused(403, "FORBIDDEN");

        // One of the routes is in another workspace, although I may see it there.
        let both = format!("/api/v1/workspaces/{}/stats/top-routes?route_ids={route},{}", world.personal.id, world.team_link.id);
        api.get(&both, &as_user(ME)).await.refused(404, "NOT_FOUND");
    }

    /// A workspace's figures are asked for by workspace, a route's by route
    /// alone: its clicks from before it was moved belong to another workspace.
    #[tokio::test]
    async fn figures_are_asked_for_by_workspace_or_by_route_alone() {
        let world = World::default();
        let server = MockServer::start().await;
        Mock::given(wiremock::matchers::any())
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!([])))
            .mount(&server)
            .await;
        let api = world.api(&server).await;
        let (workspace, route) = (world.personal.id.to_string(), world.my_link.id.to_string());
        let asked = |url: String| {
            let (api, server) = (&api, &server);
            async move {
                let before = server.received_requests().await.unwrap().len();
                api.get(&url, &as_user(ME)).await;
                let requests = server.received_requests().await.unwrap().split_off(before);
                assert!(!requests.is_empty(), "{url}");
                requests
                    .iter()
                    .map(|r| {
                        let get = |name| r.url.query_pairs().find(|(k, _)| k == name).map(|(_, v)| v.into_owned());
                        [get("workspace_id"), get("route_id"), get("owner_id")]
                    })
                    .collect::<Vec<_>>()
            }
        };
        let kinds = ["stats", "stats/daily", "stats/hourly", "stats/geographic", "stats/devices", "stats/browsers", "stats/top-destinations",
            "stats/traffic-types", "stats/summary", "stats/activity?tz=UTC", "stats/sources", "stats/variants", "clickstream"];
        for kind in kinds {
            let url = format!("/api/v1/workspaces/{workspace}/{kind}");
            for scope in asked(url.clone()).await {
                assert_eq!(scope, [Some(workspace.clone()), None, None], "{url}");
            }
            let url = format!("{url}{}route_id={route}", if kind.contains('?') { "&" } else { "?" });
            for scope in asked(url.clone()).await {
                assert_eq!(scope, [None, Some(route.clone()), None], "{url}");
            }
        }
    }

    /// Without this, a misspelled filter would return the figures of all
    /// routes, and an unreadable day those of all time.
    #[tokio::test]
    async fn misspelled_filters_and_unreadable_periods_are_refused() {
        let world = World::default();
        let server = MockServer::start().await;
        let api = world.api(&server).await;
        let days = ["daily", "geographic", "devices", "browsers", "route-performance", "top-destinations", "summary", "sources", "variants"]
            .map(|kind| (format!("/api/v1/workspaces/{}/stats/{kind}", world.personal.id), "a date"));
        let times = ["stats/hourly", "stats/traffic-types", "clickstream", "stats"]
            .map(|path| (format!("/api/v1/workspaces/{}/{path}", world.personal.id), "a time"));
        for (path, wanted) in days.into_iter().chain(times) {
            let bad = [("workspaceId=1", "'workspaceId'"), ("fromDate=2026-12-01", "'fromDate'"), ("from=soon", "from must be"), ("to=2026-13-01", "to must be")];
            for (query, named) in bad {
                let answer = api.get(&format!("{path}?{query}"), &as_user(ME)).await.refused(400, "VALIDATION_ERROR");
                let message = answer["message"].as_str().unwrap();
                assert!(message.contains(named), "{path}?{query} ({wanted}): {message}");
            }
        }
        // The path already names the workspace.
        for path in ["stats", "stats/daily", "stats/top-routes", "clickstream", "routes"] {
            let url = format!("/api/v1/workspaces/{0}/{path}?workspace_id={0}", world.personal.id);
            let answer = api.get(&url, &as_user(ME)).await.refused(400, "VALIDATION_ERROR");
            assert!(answer["message"].as_str().unwrap().contains("'workspace_id'"), "{path}: {answer}");
        }
        assert!(server.received_requests().await.unwrap().is_empty());
    }
}
