use salvo::prelude::*;
use tracing::error;

use crate::adapters::api::app_state::AppState;
use crate::adapters::clickhouse::conversion_stats_store::{Dim, StatsRequest};

pub fn routes() -> Router {
    Router::with_path("workspaces/{workspace_id}/conversions/{conversion_id}/stats/{kind}")
        .post(post_conversion_stats)
}

/// Conversion statistics. `kind` is one of `summary`, `timeseries`, `funnel`,
/// `time-to-convert`, `routes`, `geographic`, `devices`, `browsers` or
/// `sources`. The body carries what the caller knows about the conversion.
/// Callers must have checked access to the workspace.
#[endpoint(
    operation_id = "post_conversion_stats",
    parameters(
        ("workspace_id" = String, Path, description = "Workspace ID"),
        ("conversion_id" = String, Path, description = "Conversion ID"),
        ("kind" = String, Path, description = "Which statistics")
    ),
    request_body(content = StatsRequest, description = "Period, coverage, steps and segment"),
    responses(
        (status_code = 200, description = "Statistics"),
        (status_code = 400, description = "Invalid request"),
        (status_code = 404, description = "Unknown kind")
    )
)]
pub async fn post_conversion_stats(req: &mut Request, res: &mut Response, depot: &mut Depot) {
    let workspace_id: String = req.param("workspace_id").unwrap_or_default();
    let conversion_id: String = req.param("conversion_id").unwrap_or_default();
    let kind: String = req.param("kind").unwrap_or_default();
    let fail = |res: &mut Response, code: StatusCode, message: String| {
        res.status_code(code);
        res.render(Json(serde_json::json!({ "error": message })));
    };

    let q: StatsRequest = match req.parse_json().await {
        Ok(q) => q,
        Err(e) => return fail(res, StatusCode::BAD_REQUEST, e.to_string()),
    };
    if let Err(e) = q.validate() {
        return fail(res, StatusCode::BAD_REQUEST, e.to_string());
    }
    let Ok(state) = depot.get_typed::<AppState>() else {
        return fail(res, StatusCode::INTERNAL_SERVER_ERROR, "no application state".into());
    };
    let store = &state.conversion_stats_store;
    let (w, c) = (workspace_id.as_str(), conversion_id.as_str());
    let breakdown = |dim| store.breakdown(w, c, &q, dim);

    let result = match kind.as_str() {
        "summary" => store.summary(w, c, &q).await.map(|v| serde_json::to_value(v)),
        "timeseries" => store.timeseries(w, c, &q).await.map(|v| serde_json::to_value(v)),
        "funnel" => store.funnel(w, c, &q).await.map(|v| serde_json::to_value(v)),
        "time-to-convert" => store.time_to_convert(w, c, &q).await.map(|v| serde_json::to_value(v)),
        "routes" => breakdown(Dim::Route).await.map(|v| serde_json::to_value(v)),
        "geographic" => breakdown(Dim::Country).await.map(|v| serde_json::to_value(v)),
        "devices" => breakdown(Dim::Device).await.map(|v| serde_json::to_value(v)),
        "browsers" => breakdown(Dim::Browser).await.map(|v| serde_json::to_value(v)),
        "sources" => breakdown(Dim::Source).await.map(|v| serde_json::to_value(v)),
        "variants" => breakdown(Dim::Variant).await.map(|v| serde_json::to_value(v)),
        _ => return fail(res, StatusCode::NOT_FOUND, format!("unknown statistics: {kind}")),
    };
    match result {
        Ok(Ok(value)) => res.render(Json(value)),
        Ok(Err(e)) => fail(res, StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
        Err(e) => {
            error!("Conversion statistics query failed: {e:#}");
            fail(res, StatusCode::INTERNAL_SERVER_ERROR, "Failed to read conversion statistics".into());
        }
    }
}
