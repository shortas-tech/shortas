use salvo::prelude::*;
use tracing::error;
use crate::adapters::api::app_state::AppState;
use crate::dto::clickstream_dto::{
    DailyStatsDto, HourlyStatsDto, GeographicStatsDto, DeviceStatsDto,
    BrowserStatsDto, RoutePerformanceDto, TopDestinationDto, TrafficTypeStatsDto,
    SummaryStatsDto, ActivityCellDto, SourcesStatsDto, VariantsStatsDto,
};
use crate::core::clickstream_store::ClickStreamStore;

/// Get daily statistics
#[endpoint(
    operation_id = "get_daily_stats",
    summary = "Get daily aggregated statistics",
    description = "Retrieve daily click statistics with optional filtering",
    parameters(
        ("owner_id" = Option<String>, Query, description = "Filter by owner ID"),
        ("workspace_id" = Option<String>, Query, description = "Filter by workspace ID"),
        ("route_id" = Option<String>, Query, description = "Filter by route ID"),
        ("from_date" = Option<String>, Query, description = "Start date (YYYY-MM-DD)"),
        ("to_date" = Option<String>, Query, description = "End date (YYYY-MM-DD)")
    ),
    responses(
        (status_code = 200, description = "Daily statistics retrieved successfully", body = Vec<DailyStatsDto>)
    ),
    security(
        ("BearerAuth" = [])
    )
)]
pub async fn get_daily_stats(
    req: &mut Request,
    res: &mut Response,
    depot: &mut Depot,
) {
    let app_state = match depot.get_typed::<AppState>() {
        Ok(state) => state,
        Err(_) => {
            res.status_code(salvo::http::StatusCode::INTERNAL_SERVER_ERROR);
            res.render(Json(serde_json::json!({"error": "Failed to get application state"})));
            return;
        }
    };

    let owner_id = req.query::<String>("owner_id");
    let workspace_id = req.query::<String>("workspace_id");
    let route_id = req.query::<String>("route_id");
    let from_date = req.query::<String>("from_date");
    let to_date = req.query::<String>("to_date");

    match app_state.clickstream_store.get_daily_stats(
        owner_id.as_deref(),
        workspace_id.as_deref(),
        route_id.as_deref(),
        from_date.as_deref(),
        to_date.as_deref()
    ).await {
        Ok(stats) => res.render(Json(stats)),
        Err(e) => {
            error!("Error fetching daily stats: {:?}", e);
            res.status_code(salvo::http::StatusCode::INTERNAL_SERVER_ERROR);
            res.render(Json(serde_json::json!({"error": "Failed to fetch daily statistics"})));
        }
    }
}

/// Get hourly statistics
#[endpoint(
    operation_id = "get_hourly_stats",
    summary = "Get hourly aggregated statistics",
    description = "Retrieve hourly click statistics with optional filtering",
    parameters(
        ("owner_id" = Option<String>, Query, description = "Filter by owner ID"),
        ("workspace_id" = Option<String>, Query, description = "Filter by workspace ID"),
        ("route_id" = Option<String>, Query, description = "Filter by route ID"),
        ("from_hour" = Option<String>, Query, description = "Start hour (YYYY-MM-DD HH:MM:SS)"),
        ("to_hour" = Option<String>, Query, description = "End hour (YYYY-MM-DD HH:MM:SS)")
    ),
    responses(
        (status_code = 200, description = "Hourly statistics retrieved successfully", body = Vec<HourlyStatsDto>)
    ),
    security(
        ("BearerAuth" = [])
    )
)]
pub async fn get_hourly_stats(
    req: &mut Request,
    res: &mut Response,
    depot: &mut Depot,
) {
    let app_state = match depot.get_typed::<AppState>() {
        Ok(state) => state,
        Err(_) => {
            res.status_code(salvo::http::StatusCode::INTERNAL_SERVER_ERROR);
            res.render(Json(serde_json::json!({"error": "Failed to get application state"})));
            return;
        }
    };

    let owner_id = req.query::<String>("owner_id");
    let workspace_id = req.query::<String>("workspace_id");
    let route_id = req.query::<String>("route_id");
    let from_hour = req.query::<String>("from_hour");
    let to_hour = req.query::<String>("to_hour");

    match app_state.clickstream_store.get_hourly_stats(
        owner_id.as_deref(),
        workspace_id.as_deref(),
        route_id.as_deref(),
        from_hour.as_deref(),
        to_hour.as_deref()
    ).await {
        Ok(stats) => res.render(Json(stats)),
        Err(e) => {
            error!("Error fetching hourly stats: {:?}", e);
            res.status_code(salvo::http::StatusCode::INTERNAL_SERVER_ERROR);
            res.render(Json(serde_json::json!({"error": "Failed to fetch hourly statistics"})));
        }
    }
}

/// Get geographic statistics
#[endpoint(
    operation_id = "get_geographic_stats",
    summary = "Get geographic statistics",
    description = "Retrieve click statistics by geographic location",
    parameters(
        ("owner_id" = Option<String>, Query, description = "Filter by owner ID"),
        ("workspace_id" = Option<String>, Query, description = "Filter by workspace ID"),
        ("route_id" = Option<String>, Query, description = "Filter by route ID"),
        ("from_date" = Option<String>, Query, description = "Start date (YYYY-MM-DD)"),
        ("to_date" = Option<String>, Query, description = "End date (YYYY-MM-DD)")
    ),
    responses(
        (status_code = 200, description = "Geographic statistics retrieved successfully", body = Vec<GeographicStatsDto>)
    ),
    security(
        ("BearerAuth" = [])
    )
)]
pub async fn get_geographic_stats(
    req: &mut Request,
    res: &mut Response,
    depot: &mut Depot,
) {
    let app_state = match depot.get_typed::<AppState>() {
        Ok(state) => state,
        Err(_) => {
            res.status_code(salvo::http::StatusCode::INTERNAL_SERVER_ERROR);
            res.render(Json(serde_json::json!({"error": "Failed to get application state"})));
            return;
        }
    };

    let owner_id = req.query::<String>("owner_id");
    let workspace_id = req.query::<String>("workspace_id");
    let route_id = req.query::<String>("route_id");
    let from_date = req.query::<String>("from_date");
    let to_date = req.query::<String>("to_date");

    match app_state.clickstream_store.get_geographic_stats(
        owner_id.as_deref(),
        workspace_id.as_deref(),
        route_id.as_deref(),
        from_date.as_deref(),
        to_date.as_deref()
    ).await {
        Ok(stats) => res.render(Json(stats)),
        Err(e) => {
            error!("Error fetching geographic stats: {:?}", e);
            res.status_code(salvo::http::StatusCode::INTERNAL_SERVER_ERROR);
            res.render(Json(serde_json::json!({"error": "Failed to fetch geographic statistics"})));
        }
    }
}

/// Get device statistics
#[endpoint(
    operation_id = "get_device_stats",
    summary = "Get device statistics",
    description = "Retrieve click statistics by device type",
    parameters(
        ("owner_id" = Option<String>, Query, description = "Filter by owner ID"),
        ("workspace_id" = Option<String>, Query, description = "Filter by workspace ID"),
        ("route_id" = Option<String>, Query, description = "Filter by route ID"),
        ("from_date" = Option<String>, Query, description = "Start date (YYYY-MM-DD)"),
        ("to_date" = Option<String>, Query, description = "End date (YYYY-MM-DD)")
    ),
    responses(
        (status_code = 200, description = "Device statistics retrieved successfully", body = Vec<DeviceStatsDto>)
    ),
    security(
        ("BearerAuth" = [])
    )
)]
pub async fn get_device_stats(
    req: &mut Request,
    res: &mut Response,
    depot: &mut Depot,
) {
    let app_state = match depot.get_typed::<AppState>() {
        Ok(state) => state,
        Err(_) => {
            res.status_code(salvo::http::StatusCode::INTERNAL_SERVER_ERROR);
            res.render(Json(serde_json::json!({"error": "Failed to get application state"})));
            return;
        }
    };

    let owner_id = req.query::<String>("owner_id");
    let workspace_id = req.query::<String>("workspace_id");
    let route_id = req.query::<String>("route_id");
    let from_date = req.query::<String>("from_date");
    let to_date = req.query::<String>("to_date");

    match app_state.clickstream_store.get_device_stats(
        owner_id.as_deref(),
        workspace_id.as_deref(),
        route_id.as_deref(),
        from_date.as_deref(),
        to_date.as_deref()
    ).await {
        Ok(stats) => res.render(Json(stats)),
        Err(e) => {
            error!("Error fetching device stats: {:?}", e);
            res.status_code(salvo::http::StatusCode::INTERNAL_SERVER_ERROR);
            res.render(Json(serde_json::json!({"error": "Failed to fetch device statistics"})));
        }
    }
}

/// Get browser statistics
#[endpoint(
    operation_id = "get_browser_stats",
    summary = "Get browser statistics",
    description = "Retrieve click statistics by browser/user agent",
    parameters(
        ("owner_id" = Option<String>, Query, description = "Filter by owner ID"),
        ("workspace_id" = Option<String>, Query, description = "Filter by workspace ID"),
        ("route_id" = Option<String>, Query, description = "Filter by route ID"),
        ("from_date" = Option<String>, Query, description = "Start date (YYYY-MM-DD)"),
        ("to_date" = Option<String>, Query, description = "End date (YYYY-MM-DD)")
    ),
    responses(
        (status_code = 200, description = "Browser statistics retrieved successfully", body = Vec<BrowserStatsDto>)
    ),
    security(
        ("BearerAuth" = [])
    )
)]
pub async fn get_browser_stats(
    req: &mut Request,
    res: &mut Response,
    depot: &mut Depot,
) {
    let app_state = match depot.get_typed::<AppState>() {
        Ok(state) => state,
        Err(_) => {
            res.status_code(salvo::http::StatusCode::INTERNAL_SERVER_ERROR);
            res.render(Json(serde_json::json!({"error": "Failed to get application state"})));
            return;
        }
    };

    let owner_id = req.query::<String>("owner_id");
    let workspace_id = req.query::<String>("workspace_id");
    let route_id = req.query::<String>("route_id");
    let from_date = req.query::<String>("from_date");
    let to_date = req.query::<String>("to_date");

    match app_state.clickstream_store.get_browser_stats(
        owner_id.as_deref(),
        workspace_id.as_deref(),
        route_id.as_deref(),
        from_date.as_deref(),
        to_date.as_deref()
    ).await {
        Ok(stats) => res.render(Json(stats)),
        Err(e) => {
            error!("Error fetching browser stats: {:?}", e);
            res.status_code(salvo::http::StatusCode::INTERNAL_SERVER_ERROR);
            res.render(Json(serde_json::json!({"error": "Failed to fetch browser statistics"})));
        }
    }
}

/// Get route performance statistics
#[endpoint(
    operation_id = "get_route_performance",
    summary = "Get route performance statistics",
    description = "Retrieve performance metrics for routes",
    parameters(
        ("owner_id" = Option<String>, Query, description = "Filter by owner ID"),
        ("workspace_id" = Option<String>, Query, description = "Filter by workspace ID"),
        ("route_ids" = Option<String>, Query, description = "Only these routes: comma-separated route IDs. Every one with clicks is returned; limit is ignored"),
        ("from_date" = Option<String>, Query, description = "Start date (YYYY-MM-DD)"),
        ("to_date" = Option<String>, Query, description = "End date (YYYY-MM-DD)"),
        ("limit" = Option<u32>, Query, description = "Maximum number of results (default: 50)")
    ),
    responses(
        (status_code = 200, description = "Route performance retrieved successfully", body = Vec<RoutePerformanceDto>)
    ),
    security(
        ("BearerAuth" = [])
    )
)]
pub async fn get_route_performance(
    req: &mut Request,
    res: &mut Response,
    depot: &mut Depot,
) {
    let app_state = match depot.get_typed::<AppState>() {
        Ok(state) => state,
        Err(_) => {
            res.status_code(salvo::http::StatusCode::INTERNAL_SERVER_ERROR);
            res.render(Json(serde_json::json!({"error": "Failed to get application state"})));
            return;
        }
    };

    let owner_id = req.query::<String>("owner_id");
    let workspace_id = req.query::<String>("workspace_id");
    let route_ids: Option<Vec<String>> = req.query::<String>("route_ids").map(|raw| {
        raw.split(',').map(str::trim).filter(|s| !s.is_empty()).map(String::from).collect()
    });
    let from_date = req.query::<String>("from_date");
    let to_date = req.query::<String>("to_date");
    let limit = req.query::<u32>("limit");

    match app_state.clickstream_store.get_route_performance(
        owner_id.as_deref(),
        workspace_id.as_deref(),
        route_ids.as_deref(),
        from_date.as_deref(),
        to_date.as_deref(),
        limit
    ).await {
        Ok(stats) => res.render(Json(stats)),
        Err(e) => {
            error!("Error fetching route performance: {:?}", e);
            res.status_code(salvo::http::StatusCode::INTERNAL_SERVER_ERROR);
            res.render(Json(serde_json::json!({"error": "Failed to fetch route performance"})));
        }
    }
}

/// Get top destinations
#[endpoint(
    operation_id = "get_top_destinations",
    summary = "Get top destinations",
    description = "Retrieve most clicked destination URLs",
    parameters(
        ("owner_id" = Option<String>, Query, description = "Filter by owner ID"),
        ("workspace_id" = Option<String>, Query, description = "Filter by workspace ID"),
        ("route_id" = Option<String>, Query, description = "Filter by route ID"),
        ("from_date" = Option<String>, Query, description = "Start date (YYYY-MM-DD)"),
        ("to_date" = Option<String>, Query, description = "End date (YYYY-MM-DD)"),
        ("limit" = Option<u32>, Query, description = "Maximum number of results (default: 20)")
    ),
    responses(
        (status_code = 200, description = "Top destinations retrieved successfully", body = Vec<TopDestinationDto>)
    ),
    security(
        ("BearerAuth" = [])
    )
)]
pub async fn get_top_destinations(
    req: &mut Request,
    res: &mut Response,
    depot: &mut Depot,
) {
    let app_state = match depot.get_typed::<AppState>() {
        Ok(state) => state,
        Err(_) => {
            res.status_code(salvo::http::StatusCode::INTERNAL_SERVER_ERROR);
            res.render(Json(serde_json::json!({"error": "Failed to get application state"})));
            return;
        }
    };

    let owner_id = req.query::<String>("owner_id");
    let workspace_id = req.query::<String>("workspace_id");
    let route_id = req.query::<String>("route_id");
    let from_date = req.query::<String>("from_date");
    let to_date = req.query::<String>("to_date");
    let limit = req.query::<u32>("limit");

    match app_state.clickstream_store.get_top_destinations(
        owner_id.as_deref(),
        workspace_id.as_deref(),
        route_id.as_deref(),
        from_date.as_deref(),
        to_date.as_deref(),
        limit
    ).await {
        Ok(stats) => res.render(Json(stats)),
        Err(e) => {
            error!("Error fetching top destinations: {:?}", e);
            res.status_code(salvo::http::StatusCode::INTERNAL_SERVER_ERROR);
            res.render(Json(serde_json::json!({"error": "Failed to fetch top destinations"})));
        }
    }
}

/// Get traffic type statistics (bot vs human)
#[endpoint(
    operation_id = "get_traffic_type_stats",
    summary = "Get traffic type statistics",
    description = "Retrieve bot vs human traffic breakdown",
    parameters(
        ("owner_id" = Option<String>, Query, description = "Filter by owner ID"),
        ("workspace_id" = Option<String>, Query, description = "Filter by workspace ID"),
        ("route_id" = Option<String>, Query, description = "Filter by route ID"),
        ("from_hour" = Option<String>, Query, description = "Start hour (YYYY-MM-DD HH:MM:SS)"),
        ("to_hour" = Option<String>, Query, description = "End hour (YYYY-MM-DD HH:MM:SS)")
    ),
    responses(
        (status_code = 200, description = "Traffic type statistics retrieved successfully", body = Vec<TrafficTypeStatsDto>)
    ),
    security(
        ("BearerAuth" = [])
    )
)]
pub async fn get_traffic_type_stats(
    req: &mut Request,
    res: &mut Response,
    depot: &mut Depot,
) {
    let app_state = match depot.get_typed::<AppState>() {
        Ok(state) => state,
        Err(_) => {
            res.status_code(salvo::http::StatusCode::INTERNAL_SERVER_ERROR);
            res.render(Json(serde_json::json!({"error": "Failed to get application state"})));
            return;
        }
    };

    let owner_id = req.query::<String>("owner_id");
    let workspace_id = req.query::<String>("workspace_id");
    let route_id = req.query::<String>("route_id");
    let from_hour = req.query::<String>("from_hour");
    let to_hour = req.query::<String>("to_hour");

    match app_state.clickstream_store.get_traffic_type_stats(
        owner_id.as_deref(),
        workspace_id.as_deref(),
        route_id.as_deref(),
        from_hour.as_deref(),
        to_hour.as_deref()
    ).await {
        Ok(stats) => res.render(Json(stats)),
        Err(e) => {
            error!("Error fetching traffic type stats: {:?}", e);
            res.status_code(salvo::http::StatusCode::INTERNAL_SERVER_ERROR);
            res.render(Json(serde_json::json!({"error": "Failed to fetch traffic type statistics"})));
        }
    }
}

/// Filters shared by the period statistics below.
struct PeriodQuery {
    owner_id: Option<String>,
    workspace_id: Option<String>,
    route_id: Option<String>,
    from_date: Option<String>,
    to_date: Option<String>,
}

impl PeriodQuery {
    fn of(req: &mut Request) -> Self {
        Self {
            owner_id: req.query::<String>("owner_id"),
            workspace_id: req.query::<String>("workspace_id"),
            route_id: req.query::<String>("route_id"),
            from_date: req.query::<String>("from_date"),
            to_date: req.query::<String>("to_date"),
        }
    }
}

fn internal_error(res: &mut Response, what: &str, e: anyhow::Error) {
    error!("Error fetching {what}: {e:?}");
    res.status_code(salvo::http::StatusCode::INTERNAL_SERVER_ERROR);
    res.render(Json(serde_json::json!({"error": format!("Failed to fetch {what}")})));
}

fn no_state(res: &mut Response) {
    res.status_code(salvo::http::StatusCode::INTERNAL_SERVER_ERROR);
    res.render(Json(serde_json::json!({"error": "Failed to get application state"})));
}

/// Totals of a whole period, with distinct visitors counted once across it
#[endpoint(
    operation_id = "get_summary_stats",
    summary = "Get period totals",
    description = "Clicks, sessions (unique clicks), bot and human clicks, and distinct visitors counted once across the whole period",
    parameters(
        ("owner_id" = Option<String>, Query, description = "Filter by owner ID"),
        ("workspace_id" = Option<String>, Query, description = "Filter by workspace ID"),
        ("route_id" = Option<String>, Query, description = "Filter by route ID"),
        ("from_date" = Option<String>, Query, description = "Start date (YYYY-MM-DD)"),
        ("to_date" = Option<String>, Query, description = "End date (YYYY-MM-DD)")
    ),
    responses(
        (status_code = 200, description = "Period totals", body = SummaryStatsDto)
    ),
    security(("BearerAuth" = []))
)]
pub async fn get_summary_stats(req: &mut Request, res: &mut Response, depot: &mut Depot) {
    let Ok(app_state) = depot.get_typed::<AppState>() else { return no_state(res) };
    let q = PeriodQuery::of(req);
    match app_state.clickstream_store.get_summary_stats(
        q.owner_id.as_deref(), q.workspace_id.as_deref(), q.route_id.as_deref(),
        q.from_date.as_deref(), q.to_date.as_deref(),
    ).await {
        Ok(stats) => res.render(Json(stats)),
        Err(e) => internal_error(res, "summary statistics", e),
    }
}

/// Clicks per weekday and hour of day
#[endpoint(
    operation_id = "get_activity_stats",
    summary = "Get clicks by weekday and hour",
    description = "Clicks per weekday (1 = Monday) and hour of day in the given time zone",
    parameters(
        ("owner_id" = Option<String>, Query, description = "Filter by owner ID"),
        ("workspace_id" = Option<String>, Query, description = "Filter by workspace ID"),
        ("route_id" = Option<String>, Query, description = "Filter by route ID"),
        ("from_date" = Option<String>, Query, description = "Start date (YYYY-MM-DD)"),
        ("to_date" = Option<String>, Query, description = "End date (YYYY-MM-DD)"),
        ("tz" = Option<String>, Query, description = "IANA time zone, such as Europe/Kyiv (default UTC)")
    ),
    responses(
        (status_code = 200, description = "Clicks per weekday and hour", body = Vec<ActivityCellDto>),
        (status_code = 400, description = "Unknown time zone")
    ),
    security(("BearerAuth" = []))
)]
pub async fn get_activity_stats(req: &mut Request, res: &mut Response, depot: &mut Depot) {
    let Ok(app_state) = depot.get_typed::<AppState>() else { return no_state(res) };
    let q = PeriodQuery::of(req);
    let tz = req.query::<String>("tz").unwrap_or_else(|| "UTC".into());
    match app_state.clickstream_store.get_activity_stats(
        q.owner_id.as_deref(), q.workspace_id.as_deref(), q.route_id.as_deref(),
        q.from_date.as_deref(), q.to_date.as_deref(), &tz,
    ).await {
        Ok(Some(cells)) => res.render(Json(cells)),
        Ok(None) => {
            res.status_code(salvo::http::StatusCode::BAD_REQUEST);
            res.render(Json(serde_json::json!({"error": "Unknown time zone"})));
        }
        Err(e) => internal_error(res, "activity statistics", e),
    }
}

/// Clicks per traffic source
#[endpoint(
    operation_id = "get_sources_stats",
    summary = "Get clicks by traffic source",
    description = "The largest traffic sources (app:<slug>, _direct or a referrer host), with the clicks made before sources were recorded",
    parameters(
        ("owner_id" = Option<String>, Query, description = "Filter by owner ID"),
        ("workspace_id" = Option<String>, Query, description = "Filter by workspace ID"),
        ("route_id" = Option<String>, Query, description = "Filter by route ID"),
        ("from_date" = Option<String>, Query, description = "Start date (YYYY-MM-DD)"),
        ("to_date" = Option<String>, Query, description = "End date (YYYY-MM-DD)"),
        ("limit" = Option<u32>, Query, description = "Number of sources to list (default 10, at most 100)")
    ),
    responses(
        (status_code = 200, description = "Clicks by traffic source", body = SourcesStatsDto)
    ),
    security(("BearerAuth" = []))
)]
pub async fn get_sources_stats(req: &mut Request, res: &mut Response, depot: &mut Depot) {
    let Ok(app_state) = depot.get_typed::<AppState>() else { return no_state(res) };
    let q = PeriodQuery::of(req);
    let limit = req.query::<u32>("limit");
    match app_state.clickstream_store.get_sources_stats(
        q.owner_id.as_deref(), q.workspace_id.as_deref(), q.route_id.as_deref(),
        q.from_date.as_deref(), q.to_date.as_deref(), limit,
    ).await {
        Ok(stats) => res.render(Json(stats)),
        Err(e) => internal_error(res, "source statistics", e),
    }
}

/// Clicks per variant of conditional routes
#[endpoint(
    operation_id = "get_variants_stats",
    summary = "Get clicks by variant",
    description = "Clicks per variant (matched rule key, or _default) of conditional routes, with the clicks made before variants were recorded",
    parameters(
        ("owner_id" = Option<String>, Query, description = "Filter by owner ID"),
        ("workspace_id" = Option<String>, Query, description = "Filter by workspace ID"),
        ("route_id" = Option<String>, Query, description = "Filter by route ID"),
        ("from_date" = Option<String>, Query, description = "Start date (YYYY-MM-DD)"),
        ("to_date" = Option<String>, Query, description = "End date (YYYY-MM-DD)")
    ),
    responses(
        (status_code = 200, description = "Clicks by variant", body = VariantsStatsDto)
    ),
    security(("BearerAuth" = []))
)]
pub async fn get_variants_stats(req: &mut Request, res: &mut Response, depot: &mut Depot) {
    let Ok(app_state) = depot.get_typed::<AppState>() else { return no_state(res) };
    let q = PeriodQuery::of(req);
    match app_state.clickstream_store.get_variants_stats(
        q.owner_id.as_deref(), q.workspace_id.as_deref(), q.route_id.as_deref(),
        q.from_date.as_deref(), q.to_date.as_deref(),
    ).await {
        Ok(stats) => res.render(Json(stats)),
        Err(e) => internal_error(res, "variant statistics", e),
    }
}

/// Create the statistics API routes
pub fn stats_routes() -> Router {
    Router::with_path("/stats")
        .push(Router::with_path("/daily").get(get_daily_stats))
        .push(Router::with_path("/hourly").get(get_hourly_stats))
        .push(Router::with_path("/geographic").get(get_geographic_stats))
        .push(Router::with_path("/devices").get(get_device_stats))
        .push(Router::with_path("/browsers").get(get_browser_stats))
        .push(Router::with_path("/route-performance").get(get_route_performance))
        .push(Router::with_path("/top-destinations").get(get_top_destinations))
        .push(Router::with_path("/traffic-types").get(get_traffic_type_stats))
        .push(Router::with_path("/summary").get(get_summary_stats))
        .push(Router::with_path("/activity").get(get_activity_stats))
        .push(Router::with_path("/sources").get(get_sources_stats))
        .push(Router::with_path("/variants").get(get_variants_stats))
}
