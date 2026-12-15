//! ClickStream controller for analytics data.

use std::collections::HashMap;

use chrono::{DateTime, NaiveDate, Utc};
use salvo::oapi::ToSchema;
use salvo::prelude::*;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::domain::entities::ApiError;
use crate::application::services::AnalyticsAccess;
use crate::domain::traits::RouteInfo;
use crate::infrastructure::http_clients::{
    BrowserDistribution, BrowserStats, ClickStats, DailyStats, DeviceDistribution, DeviceStats,
    GeoDistribution, GeographicStats, HourlyStats, RoutePerformance, TimeSeriesPoint,
    TopDestination, TopRoute, TrafficTypeStats,
    ActivityCell, SourcesStats, StatsScope, SummaryStats, VariantsStats,
};

/// ClickStream event DTO for frontend (camelCase).
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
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

use crate::presentation::middleware::{render_error, render_success, AppState, DepotExt, UserExt};

use super::cors_preflight;

/// Analytics access checks and the `monthly_clicks` gate, shared with the MCP tools.
fn analytics_access(app_state: &AppState) -> AnalyticsAccess {
    AnalyticsAccess::new(
        app_state.route_repo.clone(),
        app_state.workspace_repo.clone(),
        app_state.entitlement_service.clone(),
    )
}

/// The checked filters of a period statistics request.
struct CheckedScope {
    owner_id: Option<String>,
    workspace_id: Option<String>,
    route_id: Option<String>,
    from_date: Option<NaiveDate>,
    to_date: Option<NaiveDate>,
}

impl CheckedScope {
    fn scope(&self) -> StatsScope<'_> {
        StatsScope {
            owner_id: self.owner_id.as_deref(),
            workspace_id: self.workspace_id.as_deref(),
            route_id: self.route_id.as_deref(),
            from_date: self.from_date,
            to_date: self.to_date,
        }
    }
}

/// Reads `workspaceId`, `routeId`, `fromDate` and `toDate`, and applies the
/// same checks as the other statistics: workspace membership, route access
/// and the analytics entitlement. Renders the error and returns `None` when
/// a check fails.
async fn checked_scope(req: &mut Request, app_state: &AppState, user_id: &str, res: &mut Response) -> Option<CheckedScope> {
    let access = analytics_access(app_state);
    let workspace_param: Option<String> = req.query("workspaceId");
    let workspace_id = match access.validate_workspace_id(workspace_param.as_deref(), user_id).await {
        Ok(wid) => wid,
        Err(e) => {
            render_error(res, e);
            return None;
        }
    };
    let route_id: Option<String> = req.query("routeId");
    let date = |name: &str| req.query::<String>(name).and_then(|s| NaiveDate::parse_from_str(&s, "%Y-%m-%d").ok());
    let (from_date, to_date) = (date("fromDate"), date("toDate"));
    let owner_id = match access.resolve_owner_filter(user_id, route_id.as_deref(), &workspace_id).await {
        Ok(owner) => owner.map(str::to_string),
        Err(e) => {
            render_error(res, e);
            return None;
        }
    };
    Some(CheckedScope { owner_id, workspace_id, route_id, from_date, to_date })
}

/// The app state and the caller, or `None` after rendering the error.
fn state_and_user<'a>(depot: &'a Depot, res: &mut Response) -> Option<(&'a AppState, String)> {
    let app_state = match depot.app_state() {
        Ok(state) => state,
        Err(e) => {
            render_error(res, ApiError::internal(e.to_string()));
            return None;
        }
    };
    match depot.user_id() {
        Ok(id) => Some((app_state, id)),
        Err(e) => {
            render_error(res, ApiError::unauthorized(e.to_string()));
            None
        }
    }
}

/// Build clickstream controller router.
pub fn clickstream_controller() -> Router {
    Router::with_path("clickstream")
        .options(cors_preflight)
        // Raw clickstream data
        .get(get_clickstream)
        // Route-specific endpoints (legacy)
        .push(
            Router::with_path("routes/{route_id}")
                .get(get_route_stats)
                .options(cors_preflight)
                .push(
                    Router::with_path("timeseries")
                        .get(get_route_time_series)
                        .options(cors_preflight),
                )
                .push(
                    Router::with_path("geo")
                        .get(get_route_geo)
                        .options(cors_preflight),
                )
                .push(
                    Router::with_path("devices")
                        .get(get_route_devices)
                        .options(cors_preflight),
                )
                .push(
                    Router::with_path("browsers")
                        .get(get_route_browsers)
                        .options(cors_preflight),
                ),
        )
        // Workspace-level endpoints (legacy)
        .push(
            Router::with_path("workspaces/{workspace_id}")
                .get(get_workspace_stats)
                .options(cors_preflight)
                .push(
                    Router::with_path("top-routes")
                        .get(get_workspace_top_routes)
                        .options(cors_preflight),
                ),
        )
        // Stats endpoints (new, matching click-aggregator-api)
        .push(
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
                .push(Router::with_path("summary").get(get_summary_stats).options(cors_preflight))
                .push(Router::with_path("activity").get(get_activity_stats).options(cors_preflight))
                .push(Router::with_path("sources").get(get_sources_stats).options(cors_preflight))
                .push(Router::with_path("variants").get(get_variants_stats).options(cors_preflight)),
        )
}

/// Get the totals of a whole period.
#[endpoint(
    operation_id = "get_summary_stats",
    summary = "Get period totals",
    description = "Clicks, sessions (unique clicks), bot and human clicks, and visitors: distinct IPs counted once across the whole period",
    tags("ClickStream"),
    parameters(
        ("workspaceId" = Option<String>, Query, description = "Filter by workspace ID (must be a workspace you belong to)"),
        ("routeId" = Option<String>, Query, description = "Filter by route ID"),
        ("fromDate" = Option<String>, Query, description = "Start date (YYYY-MM-DD)"),
        ("toDate" = Option<String>, Query, description = "End date (YYYY-MM-DD)")
    ),
    responses((status_code = 200, description = "Period totals", body = SummaryStats))
)]
pub async fn get_summary_stats(req: &mut Request, depot: &mut Depot, res: &mut Response) {
    let Some((app_state, user_id)) = state_and_user(depot, res) else { return };
    let Some(checked) = checked_scope(req, app_state, &user_id, res).await else { return };
    match app_state.click_aggregator.get_summary_stats(checked.scope()).await {
        Ok(stats) => render_success(res, stats),
        Err(e) => render_error(res, ApiError::external_service(e.to_string())),
    }
}

/// Get clicks by weekday and hour of day.
#[endpoint(
    operation_id = "get_activity_stats",
    summary = "Get clicks by weekday and hour",
    description = "Clicks per weekday (1 = Monday) and hour of day, in the given time zone",
    tags("ClickStream"),
    parameters(
        ("workspaceId" = Option<String>, Query, description = "Filter by workspace ID (must be a workspace you belong to)"),
        ("routeId" = Option<String>, Query, description = "Filter by route ID"),
        ("fromDate" = Option<String>, Query, description = "Start date (YYYY-MM-DD)"),
        ("toDate" = Option<String>, Query, description = "End date (YYYY-MM-DD)"),
        ("tz" = Option<String>, Query, description = "IANA time zone, such as Europe/Kyiv (default UTC)")
    ),
    responses(
        (status_code = 200, description = "Clicks per weekday and hour", body = Vec<ActivityCell>),
        (status_code = 400, description = "Unknown time zone")
    )
)]
pub async fn get_activity_stats(req: &mut Request, depot: &mut Depot, res: &mut Response) {
    let Some((app_state, user_id)) = state_and_user(depot, res) else { return };
    let tz: String = req.query("tz").unwrap_or_else(|| "UTC".to_string());
    let Some(checked) = checked_scope(req, app_state, &user_id, res).await else { return };
    match app_state.click_aggregator.get_activity_stats(checked.scope(), &tz).await {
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
        ("workspaceId" = Option<String>, Query, description = "Filter by workspace ID (must be a workspace you belong to)"),
        ("routeId" = Option<String>, Query, description = "Filter by route ID"),
        ("fromDate" = Option<String>, Query, description = "Start date (YYYY-MM-DD)"),
        ("toDate" = Option<String>, Query, description = "End date (YYYY-MM-DD)"),
        ("limit" = Option<u32>, Query, description = "Number of sources to list (default 10, at most 100)")
    ),
    responses((status_code = 200, description = "Clicks by traffic source", body = SourcesStats))
)]
pub async fn get_sources_stats(req: &mut Request, depot: &mut Depot, res: &mut Response) {
    let Some((app_state, user_id)) = state_and_user(depot, res) else { return };
    let limit: Option<u32> = req.query("limit");
    let Some(checked) = checked_scope(req, app_state, &user_id, res).await else { return };
    match app_state.click_aggregator.get_sources_stats(checked.scope(), limit).await {
        Ok(stats) => render_success(res, stats),
        Err(e) => render_error(res, ApiError::external_service(e.to_string())),
    }
}

/// Get clicks by variant of conditional routes.
#[endpoint(
    operation_id = "get_variants_stats",
    summary = "Get clicks by variant",
    description = "Clicks per variant (the key of the rule that matched, or _default) of conditional routes",
    tags("ClickStream"),
    parameters(
        ("workspaceId" = Option<String>, Query, description = "Filter by workspace ID (must be a workspace you belong to)"),
        ("routeId" = Option<String>, Query, description = "Filter by route ID"),
        ("fromDate" = Option<String>, Query, description = "Start date (YYYY-MM-DD)"),
        ("toDate" = Option<String>, Query, description = "End date (YYYY-MM-DD)")
    ),
    responses((status_code = 200, description = "Clicks by variant", body = VariantsStats))
)]
pub async fn get_variants_stats(req: &mut Request, depot: &mut Depot, res: &mut Response) {
    let Some((app_state, user_id)) = state_and_user(depot, res) else { return };
    let Some(checked) = checked_scope(req, app_state, &user_id, res).await else { return };
    match app_state.click_aggregator.get_variants_stats(checked.scope()).await {
        Ok(stats) => render_success(res, stats),
        Err(e) => render_error(res, ApiError::external_service(e.to_string())),
    }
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
        ("creatorId" = Option<String>, Query, description = "Filter by creator ID"),
        ("routeId" = Option<String>, Query, description = "Filter by route ID"),
        ("workspaceId" = Option<String>, Query, description = "Filter by workspace ID (must be a workspace you belong to)"),
        ("startDate" = Option<String>, Query, description = "Start date (ISO 8601)"),
        ("endDate" = Option<String>, Query, description = "End date (ISO 8601)"),
        ("limit" = Option<u32>, Query, description = "Maximum results (default: 100)"),
        ("offset" = Option<u32>, Query, description = "Offset for pagination")
    ),
    responses(
        (status_code = 200, description = "Clickstream data", body = Vec<ClickStreamEventDto>)
    )
)]
pub async fn get_clickstream(req: &mut Request, depot: &mut Depot, res: &mut Response) {
    let app_state = match depot.app_state() {
        Ok(state) => state,
        Err(e) => {
            render_error(res, ApiError::internal(e.to_string()));
            return;
        }
    };

    let user_id = match depot.user_id() {
        Ok(id) => id,
        Err(e) => {
            render_error(res, ApiError::unauthorized(e.to_string()));
            return;
        }
    };

    let creator_id: Option<String> = req.query("creatorId");
    let route_id: Option<String> = req.query("routeId");
    let workspace_id_param: Option<String> = req.query("workspaceId");
    let workspace_id = match analytics_access(app_state).validate_workspace_id(workspace_id_param.as_deref(), &user_id).await {
        Ok(wid) => wid,
        Err(e) => {
            render_error(res, e);
            return;
        }
    };
    let from: Option<DateTime<Utc>> = req
        .query::<String>("startDate")
        .and_then(|s| DateTime::parse_from_rfc3339(&s).ok())
        .map(|dt| dt.with_timezone(&Utc));
    let to: Option<DateTime<Utc>> = req
        .query::<String>("endDate")
        .and_then(|s| DateTime::parse_from_rfc3339(&s).ok())
        .map(|dt| dt.with_timezone(&Utc));
    let limit: Option<u32> = req.query("limit");
    let offset: Option<u32> = req.query("offset");

    let owner_id = match analytics_access(app_state).resolve_owner_filter(&user_id, route_id.as_deref(), &workspace_id).await {
        Ok(oid) => oid,
        Err(e) => {
            render_error(res, e);
            return;
        }
    };

    let data = match app_state
        .click_aggregator
        .get_clickstream(
            owner_id,
            creator_id.as_deref(),
            route_id.as_deref(),
            workspace_id.as_deref(),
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
#[serde(rename_all = "camelCase")]
pub struct CountryCount {
    pub country: String,
    pub count: i64,
}

/// Device count for stats.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct DeviceCount {
    pub device: String,
    pub count: i64,
}

/// Click trend for stats.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ClickTrend {
    pub date: String,
    pub clicks: i64,
}

/// Combined stats response.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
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
        ("routeId" = Option<String>, Query, description = "Filter by route ID"),
        ("workspaceId" = Option<String>, Query, description = "Filter by workspace ID (must be a workspace you belong to)"),
        ("startDate" = Option<String>, Query, description = "Start date (ISO 8601)"),
        ("endDate" = Option<String>, Query, description = "End date (ISO 8601)")
    ),
    responses(
        (status_code = 200, description = "Combined statistics", body = CombinedStats)
    )
)]
pub async fn get_stats(req: &mut Request, depot: &mut Depot, res: &mut Response) {
    let app_state = match depot.app_state() {
        Ok(state) => state,
        Err(e) => {
            render_error(res, ApiError::internal(e.to_string()));
            return;
        }
    };

    let user_id = match depot.user_id() {
        Ok(id) => id,
        Err(e) => {
            render_error(res, ApiError::unauthorized(e.to_string()));
            return;
        }
    };
    let route_id: Option<String> = req.query("routeId");
    let workspace_id_param: Option<String> = req.query("workspaceId");
    let workspace_id = match analytics_access(app_state).validate_workspace_id(workspace_id_param.as_deref(), &user_id).await {
        Ok(wid) => wid,
        Err(e) => {
            render_error(res, e);
            return;
        }
    };
    let owner_id = match analytics_access(app_state).resolve_owner_filter(&user_id, route_id.as_deref(), &workspace_id).await {
        Ok(oid) => oid,
        Err(e) => {
            render_error(res, e);
            return;
        }
    };

    let start_date: Option<NaiveDate> = req
        .query::<String>("startDate")
        .and_then(|s| {
            // Try ISO 8601 datetime first, then date-only
            DateTime::parse_from_rfc3339(&s)
                .map(|dt| dt.date_naive())
                .ok()
                .or_else(|| NaiveDate::parse_from_str(&s, "%Y-%m-%d").ok())
        });
    let end_date: Option<NaiveDate> = req
        .query::<String>("endDate")
        .and_then(|s| {
            DateTime::parse_from_rfc3339(&s)
                .map(|dt| dt.date_naive())
                .ok()
                .or_else(|| NaiveDate::parse_from_str(&s, "%Y-%m-%d").ok())
        });

    // Fetch all data concurrently
    let (daily_result, geo_result, device_result) = tokio::join!(
        app_state.click_aggregator.get_daily_stats(
            owner_id,
            workspace_id.as_deref(),
            route_id.as_deref(),
            start_date,
            end_date
        ),
        app_state.click_aggregator.get_geographic_stats(
            owner_id,
            workspace_id.as_deref(),
            route_id.as_deref(),
            start_date,
            end_date
        ),
        app_state.click_aggregator.get_device_stats(
            owner_id,
            workspace_id.as_deref(),
            route_id.as_deref(),
            start_date,
            end_date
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
        ("workspaceId" = Option<String>, Query, description = "Filter by workspace ID (must be a workspace you belong to)"),
        ("routeId" = Option<String>, Query, description = "Filter by route ID"),
        ("fromDate" = Option<String>, Query, description = "Start date (YYYY-MM-DD)"),
        ("toDate" = Option<String>, Query, description = "End date (YYYY-MM-DD)")
    ),
    responses(
        (status_code = 200, description = "Daily statistics", body = Vec<DailyStats>)
    )
)]
pub async fn get_daily_stats(req: &mut Request, depot: &mut Depot, res: &mut Response) {
    let app_state = match depot.app_state() {
        Ok(state) => state,
        Err(e) => {
            render_error(res, ApiError::internal(e.to_string()));
            return;
        }
    };

    let user_id = match depot.user_id() {
        Ok(id) => id,
        Err(e) => {
            render_error(res, ApiError::unauthorized(e.to_string()));
            return;
        }
    };
    let workspace_id_param: Option<String> = req.query("workspaceId");
    let workspace_id = match analytics_access(app_state).validate_workspace_id(workspace_id_param.as_deref(), &user_id).await {
        Ok(wid) => wid,
        Err(e) => {
            render_error(res, e);
            return;
        }
    };
    let route_id: Option<String> = req.query("routeId");
    let from_date: Option<NaiveDate> = req
        .query::<String>("fromDate")
        .and_then(|s| NaiveDate::parse_from_str(&s, "%Y-%m-%d").ok());
    let to_date: Option<NaiveDate> = req
        .query::<String>("toDate")
        .and_then(|s| NaiveDate::parse_from_str(&s, "%Y-%m-%d").ok());

    let owner_id = match analytics_access(app_state).resolve_owner_filter(&user_id, route_id.as_deref(), &workspace_id).await {
        Ok(oid) => oid,
        Err(e) => {
            render_error(res, e);
            return;
        }
    };

    match app_state
        .click_aggregator
        .get_daily_stats(owner_id, workspace_id.as_deref(), route_id.as_deref(), from_date, to_date)
        .await
    {
        Ok(stats) => render_success(res, stats),
        Err(e) => render_error(res, ApiError::external_service(e.to_string())),
    }
}

/// Get hourly statistics.
#[endpoint(
    operation_id = "get_hourly_stats",
    summary = "Get hourly statistics",
    description = "Get hourly aggregated click statistics",
    tags("ClickStream"),
    parameters(
        ("workspaceId" = Option<String>, Query, description = "Filter by workspace ID (must be a workspace you belong to)"),
        ("routeId" = Option<String>, Query, description = "Filter by route ID"),
        ("fromHour" = Option<String>, Query, description = "Start hour (ISO 8601)"),
        ("toHour" = Option<String>, Query, description = "End hour (ISO 8601)")
    ),
    responses(
        (status_code = 200, description = "Hourly statistics", body = Vec<HourlyStats>)
    )
)]
pub async fn get_hourly_stats(req: &mut Request, depot: &mut Depot, res: &mut Response) {
    let app_state = match depot.app_state() {
        Ok(state) => state,
        Err(e) => {
            render_error(res, ApiError::internal(e.to_string()));
            return;
        }
    };

    let user_id = match depot.user_id() {
        Ok(id) => id,
        Err(e) => {
            render_error(res, ApiError::unauthorized(e.to_string()));
            return;
        }
    };
    let workspace_id_param: Option<String> = req.query("workspaceId");
    let workspace_id = match analytics_access(app_state).validate_workspace_id(workspace_id_param.as_deref(), &user_id).await {
        Ok(wid) => wid,
        Err(e) => {
            render_error(res, e);
            return;
        }
    };
    let route_id: Option<String> = req.query("routeId");
    let from_hour: Option<DateTime<Utc>> = req
        .query::<String>("fromHour")
        .and_then(|s| DateTime::parse_from_rfc3339(&s).ok())
        .map(|dt| dt.with_timezone(&Utc));
    let to_hour: Option<DateTime<Utc>> = req
        .query::<String>("toHour")
        .and_then(|s| DateTime::parse_from_rfc3339(&s).ok())
        .map(|dt| dt.with_timezone(&Utc));

    let owner_id = match analytics_access(app_state).resolve_owner_filter(&user_id, route_id.as_deref(), &workspace_id).await {
        Ok(oid) => oid,
        Err(e) => {
            render_error(res, e);
            return;
        }
    };

    match app_state
        .click_aggregator
        .get_hourly_stats(owner_id, workspace_id.as_deref(), route_id.as_deref(), from_hour, to_hour)
        .await
    {
        Ok(stats) => render_success(res, stats),
        Err(e) => render_error(res, ApiError::external_service(e.to_string())),
    }
}

/// Get geographic statistics.
#[endpoint(
    operation_id = "get_geographic_stats",
    summary = "Get geographic statistics",
    description = "Get click statistics by geographic location",
    tags("ClickStream"),
    parameters(
        ("workspaceId" = Option<String>, Query, description = "Filter by workspace ID (must be a workspace you belong to)"),
        ("routeId" = Option<String>, Query, description = "Filter by route ID"),
        ("fromDate" = Option<String>, Query, description = "Start date (YYYY-MM-DD)"),
        ("toDate" = Option<String>, Query, description = "End date (YYYY-MM-DD)")
    ),
    responses(
        (status_code = 200, description = "Geographic statistics", body = Vec<GeographicStats>)
    )
)]
pub async fn get_geographic_stats(req: &mut Request, depot: &mut Depot, res: &mut Response) {
    let app_state = match depot.app_state() {
        Ok(state) => state,
        Err(e) => {
            render_error(res, ApiError::internal(e.to_string()));
            return;
        }
    };

    let user_id = match depot.user_id() {
        Ok(id) => id,
        Err(e) => {
            render_error(res, ApiError::unauthorized(e.to_string()));
            return;
        }
    };
    let workspace_id_param: Option<String> = req.query("workspaceId");
    let workspace_id = match analytics_access(app_state).validate_workspace_id(workspace_id_param.as_deref(), &user_id).await {
        Ok(wid) => wid,
        Err(e) => {
            render_error(res, e);
            return;
        }
    };
    let route_id: Option<String> = req.query("routeId");
    let from_date: Option<NaiveDate> = req
        .query::<String>("fromDate")
        .and_then(|s| NaiveDate::parse_from_str(&s, "%Y-%m-%d").ok());
    let to_date: Option<NaiveDate> = req
        .query::<String>("toDate")
        .and_then(|s| NaiveDate::parse_from_str(&s, "%Y-%m-%d").ok());

    let owner_id = match analytics_access(app_state).resolve_owner_filter(&user_id, route_id.as_deref(), &workspace_id).await {
        Ok(oid) => oid,
        Err(e) => {
            render_error(res, e);
            return;
        }
    };

    match app_state
        .click_aggregator
        .get_geographic_stats(owner_id, workspace_id.as_deref(), route_id.as_deref(), from_date, to_date)
        .await
    {
        Ok(stats) => render_success(res, stats),
        Err(e) => render_error(res, ApiError::external_service(e.to_string())),
    }
}

/// Get device statistics.
#[endpoint(
    operation_id = "get_device_stats",
    summary = "Get device statistics",
    description = "Get click statistics by device type",
    tags("ClickStream"),
    parameters(
        ("workspaceId" = Option<String>, Query, description = "Filter by workspace ID (must be a workspace you belong to)"),
        ("routeId" = Option<String>, Query, description = "Filter by route ID"),
        ("fromDate" = Option<String>, Query, description = "Start date (YYYY-MM-DD)"),
        ("toDate" = Option<String>, Query, description = "End date (YYYY-MM-DD)")
    ),
    responses(
        (status_code = 200, description = "Device statistics", body = Vec<DeviceStats>)
    )
)]
pub async fn get_device_stats(req: &mut Request, depot: &mut Depot, res: &mut Response) {
    let app_state = match depot.app_state() {
        Ok(state) => state,
        Err(e) => {
            render_error(res, ApiError::internal(e.to_string()));
            return;
        }
    };

    let user_id = match depot.user_id() {
        Ok(id) => id,
        Err(e) => {
            render_error(res, ApiError::unauthorized(e.to_string()));
            return;
        }
    };
    let workspace_id_param: Option<String> = req.query("workspaceId");
    let workspace_id = match analytics_access(app_state).validate_workspace_id(workspace_id_param.as_deref(), &user_id).await {
        Ok(wid) => wid,
        Err(e) => {
            render_error(res, e);
            return;
        }
    };
    let route_id: Option<String> = req.query("routeId");
    let from_date: Option<NaiveDate> = req
        .query::<String>("fromDate")
        .and_then(|s| NaiveDate::parse_from_str(&s, "%Y-%m-%d").ok());
    let to_date: Option<NaiveDate> = req
        .query::<String>("toDate")
        .and_then(|s| NaiveDate::parse_from_str(&s, "%Y-%m-%d").ok());

    let owner_id = match analytics_access(app_state).resolve_owner_filter(&user_id, route_id.as_deref(), &workspace_id).await {
        Ok(oid) => oid,
        Err(e) => {
            render_error(res, e);
            return;
        }
    };

    match app_state
        .click_aggregator
        .get_device_stats(owner_id, workspace_id.as_deref(), route_id.as_deref(), from_date, to_date)
        .await
    {
        Ok(stats) => render_success(res, stats),
        Err(e) => render_error(res, ApiError::external_service(e.to_string())),
    }
}

/// Get browser statistics.
#[endpoint(
    operation_id = "get_browser_stats",
    summary = "Get browser statistics",
    description = "Get click statistics by browser/user agent",
    tags("ClickStream"),
    parameters(
        ("workspaceId" = Option<String>, Query, description = "Filter by workspace ID (must be a workspace you belong to)"),
        ("routeId" = Option<String>, Query, description = "Filter by route ID"),
        ("fromDate" = Option<String>, Query, description = "Start date (YYYY-MM-DD)"),
        ("toDate" = Option<String>, Query, description = "End date (YYYY-MM-DD)")
    ),
    responses(
        (status_code = 200, description = "Browser statistics", body = Vec<BrowserStats>)
    )
)]
pub async fn get_browser_stats(req: &mut Request, depot: &mut Depot, res: &mut Response) {
    let app_state = match depot.app_state() {
        Ok(state) => state,
        Err(e) => {
            render_error(res, ApiError::internal(e.to_string()));
            return;
        }
    };

    let user_id = match depot.user_id() {
        Ok(id) => id,
        Err(e) => {
            render_error(res, ApiError::unauthorized(e.to_string()));
            return;
        }
    };
    let workspace_id_param: Option<String> = req.query("workspaceId");
    let workspace_id = match analytics_access(app_state).validate_workspace_id(workspace_id_param.as_deref(), &user_id).await {
        Ok(wid) => wid,
        Err(e) => {
            render_error(res, e);
            return;
        }
    };
    let route_id: Option<String> = req.query("routeId");
    let from_date: Option<NaiveDate> = req
        .query::<String>("fromDate")
        .and_then(|s| NaiveDate::parse_from_str(&s, "%Y-%m-%d").ok());
    let to_date: Option<NaiveDate> = req
        .query::<String>("toDate")
        .and_then(|s| NaiveDate::parse_from_str(&s, "%Y-%m-%d").ok());

    let owner_id = match analytics_access(app_state).resolve_owner_filter(&user_id, route_id.as_deref(), &workspace_id).await {
        Ok(oid) => oid,
        Err(e) => {
            render_error(res, e);
            return;
        }
    };

    match app_state
        .click_aggregator
        .get_browser_stats(owner_id, workspace_id.as_deref(), route_id.as_deref(), from_date, to_date)
        .await
    {
        Ok(stats) => render_success(res, stats),
        Err(e) => render_error(res, ApiError::external_service(e.to_string())),
    }
}

/// Get route performance statistics.
#[endpoint(
    operation_id = "get_route_performance",
    summary = "Get route performance",
    description = "Get performance metrics for routes",
    tags("ClickStream"),
    parameters(
        ("workspaceId" = Option<String>, Query, description = "Filter by workspace ID (must be a workspace you belong to)"),
        ("fromDate" = Option<String>, Query, description = "Start date (YYYY-MM-DD)"),
        ("toDate" = Option<String>, Query, description = "End date (YYYY-MM-DD)"),
        ("limit" = Option<u32>, Query, description = "Maximum results (default: 50)")
    ),
    responses(
        (status_code = 200, description = "Route performance", body = Vec<RoutePerformance>)
    )
)]
pub async fn get_route_performance(req: &mut Request, depot: &mut Depot, res: &mut Response) {
    let app_state = match depot.app_state() {
        Ok(state) => state,
        Err(e) => {
            render_error(res, ApiError::internal(e.to_string()));
            return;
        }
    };

    let user_id = match depot.user_id() {
        Ok(id) => id,
        Err(e) => {
            render_error(res, ApiError::unauthorized(e.to_string()));
            return;
        }
    };
    let workspace_id_param: Option<String> = req.query("workspaceId");
    let workspace_id = match analytics_access(app_state).validate_workspace_id(workspace_id_param.as_deref(), &user_id).await {
        Ok(wid) => wid,
        Err(e) => {
            render_error(res, e);
            return;
        }
    };
    let from_date: Option<NaiveDate> = req
        .query::<String>("fromDate")
        .and_then(|s| NaiveDate::parse_from_str(&s, "%Y-%m-%d").ok());
    let to_date: Option<NaiveDate> = req
        .query::<String>("toDate")
        .and_then(|s| NaiveDate::parse_from_str(&s, "%Y-%m-%d").ok());
    let limit: Option<u32> = req.query("limit");

    let owner_id = match analytics_access(app_state).resolve_owner_filter(&user_id, None, &workspace_id).await {
        Ok(oid) => oid,
        Err(e) => {
            render_error(res, e);
            return;
        }
    };

    let stats = match app_state
        .click_aggregator
        .get_route_performance(owner_id, workspace_id.as_deref(), None, from_date, to_date, limit)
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
        ("workspaceId" = Option<String>, Query, description = "Filter by workspace ID (must be a workspace you belong to)"),
        ("routeId" = Option<String>, Query, description = "Filter by route ID"),
        ("fromDate" = Option<String>, Query, description = "Start date (YYYY-MM-DD)"),
        ("toDate" = Option<String>, Query, description = "End date (YYYY-MM-DD)"),
        ("limit" = Option<u32>, Query, description = "Maximum results (default: 20)")
    ),
    responses(
        (status_code = 200, description = "Top destinations", body = Vec<TopDestination>)
    )
)]
pub async fn get_top_destinations(req: &mut Request, depot: &mut Depot, res: &mut Response) {
    let app_state = match depot.app_state() {
        Ok(state) => state,
        Err(e) => {
            render_error(res, ApiError::internal(e.to_string()));
            return;
        }
    };

    let user_id = match depot.user_id() {
        Ok(id) => id,
        Err(e) => {
            render_error(res, ApiError::unauthorized(e.to_string()));
            return;
        }
    };
    let workspace_id_param: Option<String> = req.query("workspaceId");
    let workspace_id = match analytics_access(app_state).validate_workspace_id(workspace_id_param.as_deref(), &user_id).await {
        Ok(wid) => wid,
        Err(e) => {
            render_error(res, e);
            return;
        }
    };
    let route_id: Option<String> = req.query("routeId");
    let from_date: Option<NaiveDate> = req
        .query::<String>("fromDate")
        .and_then(|s| NaiveDate::parse_from_str(&s, "%Y-%m-%d").ok());
    let to_date: Option<NaiveDate> = req
        .query::<String>("toDate")
        .and_then(|s| NaiveDate::parse_from_str(&s, "%Y-%m-%d").ok());
    let limit: Option<u32> = req.query("limit");

    let owner_id = match analytics_access(app_state).resolve_owner_filter(&user_id, route_id.as_deref(), &workspace_id).await {
        Ok(oid) => oid,
        Err(e) => {
            render_error(res, e);
            return;
        }
    };

    match app_state
        .click_aggregator
        .get_top_destinations(
            owner_id,
            workspace_id.as_deref(),
            route_id.as_deref(),
            from_date,
            to_date,
            limit,
        )
        .await
    {
        Ok(stats) => render_success(res, stats),
        Err(e) => render_error(res, ApiError::external_service(e.to_string())),
    }
}

/// Get traffic type statistics.
#[endpoint(
    operation_id = "get_traffic_type_stats",
    summary = "Get traffic type statistics",
    description = "Get bot vs human traffic breakdown",
    tags("ClickStream"),
    parameters(
        ("workspaceId" = Option<String>, Query, description = "Filter by workspace ID (must be a workspace you belong to)"),
        ("routeId" = Option<String>, Query, description = "Filter by route ID"),
        ("fromHour" = Option<String>, Query, description = "Start hour (ISO 8601)"),
        ("toHour" = Option<String>, Query, description = "End hour (ISO 8601)")
    ),
    responses(
        (status_code = 200, description = "Traffic type statistics", body = Vec<TrafficTypeStats>)
    )
)]
pub async fn get_traffic_type_stats(req: &mut Request, depot: &mut Depot, res: &mut Response) {
    let app_state = match depot.app_state() {
        Ok(state) => state,
        Err(e) => {
            render_error(res, ApiError::internal(e.to_string()));
            return;
        }
    };

    let user_id = match depot.user_id() {
        Ok(id) => id,
        Err(e) => {
            render_error(res, ApiError::unauthorized(e.to_string()));
            return;
        }
    };
    let workspace_id_param: Option<String> = req.query("workspaceId");
    let workspace_id = match analytics_access(app_state).validate_workspace_id(workspace_id_param.as_deref(), &user_id).await {
        Ok(wid) => wid,
        Err(e) => {
            render_error(res, e);
            return;
        }
    };
    let route_id: Option<String> = req.query("routeId");
    let from_hour: Option<DateTime<Utc>> = req
        .query::<String>("fromHour")
        .and_then(|s| DateTime::parse_from_rfc3339(&s).ok())
        .map(|dt| dt.with_timezone(&Utc));
    let to_hour: Option<DateTime<Utc>> = req
        .query::<String>("toHour")
        .and_then(|s| DateTime::parse_from_rfc3339(&s).ok())
        .map(|dt| dt.with_timezone(&Utc));

    let owner_id = match analytics_access(app_state).resolve_owner_filter(&user_id, route_id.as_deref(), &workspace_id).await {
        Ok(oid) => oid,
        Err(e) => {
            render_error(res, e);
            return;
        }
    };

    match app_state
        .click_aggregator
        .get_traffic_type_stats(owner_id, workspace_id.as_deref(), route_id.as_deref(), from_hour, to_hour)
        .await
    {
        Ok(stats) => render_success(res, stats),
        Err(e) => render_error(res, ApiError::external_service(e.to_string())),
    }
}

// ============================================================================
// Legacy route-specific endpoints
// ============================================================================

/// Get route statistics.
#[endpoint(
    operation_id = "get_route_stats",
    summary = "Get route stats",
    description = "Get click statistics for a route",
    tags("ClickStream"),
    parameters(
        ("route_id" = String, Path, description = "Route ID"),
        ("from" = Option<String>, Query, description = "Start date (ISO 8601)"),
        ("to" = Option<String>, Query, description = "End date (ISO 8601)")
    ),
    responses(
        (status_code = 200, description = "Route statistics", body = ClickStats)
    )
)]
pub async fn get_route_stats(req: &mut Request, depot: &mut Depot, res: &mut Response) {
    let app_state = match depot.app_state() {
        Ok(state) => state,
        Err(e) => {
            render_error(res, ApiError::internal(e.to_string()));
            return;
        }
    };

    let user_id = match depot.user_id() {
        Ok(id) => id,
        Err(e) => {
            render_error(res, ApiError::unauthorized(e.to_string()));
            return;
        }
    };
    let route_id: String = req.param("route_id").unwrap_or_default();
    if let Err(e) = analytics_access(app_state).authorize_route(&user_id, &route_id).await {
        render_error(res, e);
        return;
    }
    let from: Option<DateTime<Utc>> = req
        .query::<String>("from")
        .and_then(|s| DateTime::parse_from_rfc3339(&s).ok())
        .map(|dt| dt.with_timezone(&Utc));
    let to: Option<DateTime<Utc>> = req
        .query::<String>("to")
        .and_then(|s| DateTime::parse_from_rfc3339(&s).ok())
        .map(|dt| dt.with_timezone(&Utc));

    match app_state
        .click_aggregator
        .get_route_stats(&route_id, from, to)
        .await
    {
        Ok(stats) => render_success(res, stats),
        Err(e) => render_error(res, ApiError::external_service(e.to_string())),
    }
}

/// Get route time series data.
#[endpoint(
    operation_id = "get_route_time_series",
    summary = "Get route time series",
    description = "Get time series click data for a route",
    tags("ClickStream"),
    parameters(
        ("route_id" = String, Path, description = "Route ID"),
        ("from" = String, Query, description = "Start date (ISO 8601)"),
        ("to" = String, Query, description = "End date (ISO 8601)"),
        ("interval" = Option<String>, Query, description = "Interval (hour, day, week, month)")
    ),
    responses(
        (status_code = 200, description = "Time series data", body = Vec<TimeSeriesPoint>)
    )
)]
pub async fn get_route_time_series(req: &mut Request, depot: &mut Depot, res: &mut Response) {
    let app_state = match depot.app_state() {
        Ok(state) => state,
        Err(e) => {
            render_error(res, ApiError::internal(e.to_string()));
            return;
        }
    };

    let user_id = match depot.user_id() {
        Ok(id) => id,
        Err(e) => {
            render_error(res, ApiError::unauthorized(e.to_string()));
            return;
        }
    };
    let route_id: String = req.param("route_id").unwrap_or_default();
    if let Err(e) = analytics_access(app_state).authorize_route(&user_id, &route_id).await {
        render_error(res, e);
        return;
    }
    let from_str: String = req.query("from").unwrap_or_default();
    let to_str: String = req.query("to").unwrap_or_default();
    let interval: String = req.query("interval").unwrap_or_else(|| "day".to_string());

    let from = match DateTime::parse_from_rfc3339(&from_str) {
        Ok(dt) => dt.with_timezone(&Utc),
        Err(_) => {
            render_error(res, ApiError::validation("Invalid 'from' date format"));
            return;
        }
    };

    let to = match DateTime::parse_from_rfc3339(&to_str) {
        Ok(dt) => dt.with_timezone(&Utc),
        Err(_) => {
            render_error(res, ApiError::validation("Invalid 'to' date format"));
            return;
        }
    };

    match app_state
        .click_aggregator
        .get_route_time_series(&route_id, from, to, &interval)
        .await
    {
        Ok(series) => render_success(res, series),
        Err(e) => render_error(res, ApiError::external_service(e.to_string())),
    }
}

/// Get route geographic distribution.
#[endpoint(
    operation_id = "get_route_geo",
    summary = "Get route geo distribution",
    description = "Get geographic distribution of clicks for a route",
    tags("ClickStream"),
    parameters(
        ("route_id" = String, Path, description = "Route ID"),
        ("from" = Option<String>, Query, description = "Start date (ISO 8601)"),
        ("to" = Option<String>, Query, description = "End date (ISO 8601)"),
        ("limit" = Option<i32>, Query, description = "Maximum results")
    ),
    responses(
        (status_code = 200, description = "Geographic distribution", body = Vec<GeoDistribution>)
    )
)]
pub async fn get_route_geo(req: &mut Request, depot: &mut Depot, res: &mut Response) {
    let app_state = match depot.app_state() {
        Ok(state) => state,
        Err(e) => {
            render_error(res, ApiError::internal(e.to_string()));
            return;
        }
    };

    let user_id = match depot.user_id() {
        Ok(id) => id,
        Err(e) => {
            render_error(res, ApiError::unauthorized(e.to_string()));
            return;
        }
    };
    let route_id: String = req.param("route_id").unwrap_or_default();
    if let Err(e) = analytics_access(app_state).authorize_route(&user_id, &route_id).await {
        render_error(res, e);
        return;
    }
    let from: Option<DateTime<Utc>> = req
        .query::<String>("from")
        .and_then(|s| DateTime::parse_from_rfc3339(&s).ok())
        .map(|dt| dt.with_timezone(&Utc));
    let to: Option<DateTime<Utc>> = req
        .query::<String>("to")
        .and_then(|s| DateTime::parse_from_rfc3339(&s).ok())
        .map(|dt| dt.with_timezone(&Utc));
    let limit: Option<i32> = req.query("limit");

    match app_state
        .click_aggregator
        .get_route_geo(&route_id, from, to, limit)
        .await
    {
        Ok(geo) => render_success(res, geo),
        Err(e) => render_error(res, ApiError::external_service(e.to_string())),
    }
}

/// Get route device distribution.
#[endpoint(
    operation_id = "get_route_devices",
    summary = "Get route device distribution",
    description = "Get device type distribution of clicks for a route",
    tags("ClickStream"),
    parameters(
        ("route_id" = String, Path, description = "Route ID"),
        ("from" = Option<String>, Query, description = "Start date (ISO 8601)"),
        ("to" = Option<String>, Query, description = "End date (ISO 8601)")
    ),
    responses(
        (status_code = 200, description = "Device distribution", body = Vec<DeviceDistribution>)
    )
)]
pub async fn get_route_devices(req: &mut Request, depot: &mut Depot, res: &mut Response) {
    let app_state = match depot.app_state() {
        Ok(state) => state,
        Err(e) => {
            render_error(res, ApiError::internal(e.to_string()));
            return;
        }
    };

    let user_id = match depot.user_id() {
        Ok(id) => id,
        Err(e) => {
            render_error(res, ApiError::unauthorized(e.to_string()));
            return;
        }
    };
    let route_id: String = req.param("route_id").unwrap_or_default();
    if let Err(e) = analytics_access(app_state).authorize_route(&user_id, &route_id).await {
        render_error(res, e);
        return;
    }
    let from: Option<DateTime<Utc>> = req
        .query::<String>("from")
        .and_then(|s| DateTime::parse_from_rfc3339(&s).ok())
        .map(|dt| dt.with_timezone(&Utc));
    let to: Option<DateTime<Utc>> = req
        .query::<String>("to")
        .and_then(|s| DateTime::parse_from_rfc3339(&s).ok())
        .map(|dt| dt.with_timezone(&Utc));

    match app_state
        .click_aggregator
        .get_route_devices(&route_id, from, to)
        .await
    {
        Ok(devices) => render_success(res, devices),
        Err(e) => render_error(res, ApiError::external_service(e.to_string())),
    }
}

/// Get route browser distribution.
#[endpoint(
    operation_id = "get_route_browsers",
    summary = "Get route browser distribution",
    description = "Get browser distribution of clicks for a route",
    tags("ClickStream"),
    parameters(
        ("route_id" = String, Path, description = "Route ID"),
        ("from" = Option<String>, Query, description = "Start date (ISO 8601)"),
        ("to" = Option<String>, Query, description = "End date (ISO 8601)")
    ),
    responses(
        (status_code = 200, description = "Browser distribution", body = Vec<BrowserDistribution>)
    )
)]
pub async fn get_route_browsers(req: &mut Request, depot: &mut Depot, res: &mut Response) {
    let app_state = match depot.app_state() {
        Ok(state) => state,
        Err(e) => {
            render_error(res, ApiError::internal(e.to_string()));
            return;
        }
    };

    let user_id = match depot.user_id() {
        Ok(id) => id,
        Err(e) => {
            render_error(res, ApiError::unauthorized(e.to_string()));
            return;
        }
    };
    let route_id: String = req.param("route_id").unwrap_or_default();
    if let Err(e) = analytics_access(app_state).authorize_route(&user_id, &route_id).await {
        render_error(res, e);
        return;
    }
    let from: Option<DateTime<Utc>> = req
        .query::<String>("from")
        .and_then(|s| DateTime::parse_from_rfc3339(&s).ok())
        .map(|dt| dt.with_timezone(&Utc));
    let to: Option<DateTime<Utc>> = req
        .query::<String>("to")
        .and_then(|s| DateTime::parse_from_rfc3339(&s).ok())
        .map(|dt| dt.with_timezone(&Utc));

    match app_state
        .click_aggregator
        .get_route_browsers(&route_id, from, to)
        .await
    {
        Ok(browsers) => render_success(res, browsers),
        Err(e) => render_error(res, ApiError::external_service(e.to_string())),
    }
}

// ============================================================================
// Legacy workspace endpoints
// ============================================================================

/// Get workspace statistics.
#[endpoint(
    operation_id = "get_workspace_stats",
    summary = "Get workspace stats",
    description = "Get aggregated click statistics for a workspace",
    tags("ClickStream"),
    parameters(
        ("workspace_id" = String, Path, description = "Workspace ID"),
        ("from" = Option<String>, Query, description = "Start date (ISO 8601)"),
        ("to" = Option<String>, Query, description = "End date (ISO 8601)")
    ),
    responses(
        (status_code = 200, description = "Workspace statistics", body = ClickStats)
    )
)]
pub async fn get_workspace_stats(req: &mut Request, depot: &mut Depot, res: &mut Response) {
    let app_state = match depot.app_state() {
        Ok(state) => state,
        Err(e) => {
            render_error(res, ApiError::internal(e.to_string()));
            return;
        }
    };

    let user_id = match depot.user_id() {
        Ok(id) => id,
        Err(e) => {
            render_error(res, ApiError::unauthorized(e.to_string()));
            return;
        }
    };
    let workspace_id: String = req.param("workspace_id").unwrap_or_default();
    if let Err(e) = analytics_access(app_state).authorize_workspace(&user_id, &workspace_id).await {
        render_error(res, e);
        return;
    }
    let from: Option<DateTime<Utc>> = req
        .query::<String>("from")
        .and_then(|s| DateTime::parse_from_rfc3339(&s).ok())
        .map(|dt| dt.with_timezone(&Utc));
    let to: Option<DateTime<Utc>> = req
        .query::<String>("to")
        .and_then(|s| DateTime::parse_from_rfc3339(&s).ok())
        .map(|dt| dt.with_timezone(&Utc));

    match app_state
        .click_aggregator
        .get_workspace_stats(&workspace_id, from, to)
        .await
    {
        Ok(stats) => render_success(res, stats),
        Err(e) => render_error(res, ApiError::external_service(e.to_string())),
    }
}

/// Most route ids one top-routes request may name.
const MAX_TOP_ROUTE_IDS: usize = 100;

/// Parses the comma-separated `routeIds` filter of the workspace top routes.
fn parse_top_route_ids(raw: Option<&str>) -> Result<Option<Vec<Uuid>>, ApiError> {
    let Some(raw) = raw else { return Ok(None) };
    let ids = raw
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(Uuid::parse_str)
        .collect::<Result<Vec<_>, _>>()
        .map_err(|_| ApiError::validation("routeIds must be comma-separated route IDs"))?;
    if ids.len() > MAX_TOP_ROUTE_IDS {
        return Err(ApiError::validation(format!("At most {MAX_TOP_ROUTE_IDS} routeIds")));
    }
    Ok(Some(ids))
}

/// Get top routes for a workspace.
#[endpoint(
    operation_id = "get_workspace_top_routes",
    summary = "Get workspace top routes",
    description = "Get top performing routes in a workspace by clicks",
    tags("ClickStream"),
    parameters(
        ("workspace_id" = String, Path, description = "Workspace ID"),
        ("routeIds" = Option<String>, Query, description = "Only these routes: comma-separated route IDs, at most 100. Routes without clicks in the period are absent; limit is ignored"),
        ("from" = Option<String>, Query, description = "Start date (ISO 8601)"),
        ("to" = Option<String>, Query, description = "End date (ISO 8601)"),
        ("limit" = Option<i32>, Query, description = "Maximum results")
    ),
    responses(
        (status_code = 200, description = "Top routes", body = Vec<TopRoute>),
        (status_code = 400, description = "Invalid routeIds")
    )
)]
pub async fn get_workspace_top_routes(req: &mut Request, depot: &mut Depot, res: &mut Response) {
    let app_state = match depot.app_state() {
        Ok(state) => state,
        Err(e) => {
            render_error(res, ApiError::internal(e.to_string()));
            return;
        }
    };

    let user_id = match depot.user_id() {
        Ok(id) => id,
        Err(e) => {
            render_error(res, ApiError::unauthorized(e.to_string()));
            return;
        }
    };
    let workspace_id: String = req.param("workspace_id").unwrap_or_default();
    if let Err(e) = analytics_access(app_state).authorize_workspace(&user_id, &workspace_id).await {
        render_error(res, e);
        return;
    }
    let from: Option<DateTime<Utc>> = req
        .query::<String>("from")
        .and_then(|s| DateTime::parse_from_rfc3339(&s).ok())
        .map(|dt| dt.with_timezone(&Utc));
    let to: Option<DateTime<Utc>> = req
        .query::<String>("to")
        .and_then(|s| DateTime::parse_from_rfc3339(&s).ok())
        .map(|dt| dt.with_timezone(&Utc));
    let limit: Option<i32> = req.query("limit");
    let route_ids = match parse_top_route_ids(req.query::<String>("routeIds").as_deref()) {
        Ok(ids) => ids,
        Err(e) => {
            render_error(res, e);
            return;
        }
    };

    match app_state
        .click_aggregator
        .get_workspace_top_routes(&workspace_id, route_ids.as_deref(), from, to, limit)
        .await
    {
        Ok(routes) => render_success(res, routes),
        Err(e) => render_error(res, ApiError::external_service(e.to_string())),
    }
}

#[cfg(test)]
mod top_route_ids_tests {
    use super::*;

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
}
