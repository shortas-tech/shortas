//! Statistics: only counted figures, never single clicks or visitors.

use std::collections::HashMap;

use chrono::NaiveDate;
use salvo::prelude::*;
use serde_json::{json, Value};

use super::{id, number, Answer, Call, Reply};
use crate::application::links::{top, DateRange};
use crate::application::services::StatsParams;
use crate::domain::entities::{ApiError, EntitlementKey, Result};
use crate::infrastructure::http_clients::StatsScope;

/// Entries of a breakdown, unless asked otherwise, and at most.
const DEFAULT_LIMIT: i32 = 10;
const MAX_LIMIT: i32 = 100;

fn range(req: &Request) -> Result<DateRange> {
    DateRange::parse(req.query::<String>("from").as_deref(), req.query::<String>("to").as_deref())
}

fn external(e: anyhow::Error) -> ApiError {
    ApiError::external_service(e.to_string())
}

/// What to count: one route, or the whole workspace of the key.
struct Scope {
    workspace: String,
    route: Option<String>,
    range: DateRange,
}

impl Scope {
    /// Refused over the Owner's click limit, like in the dashboard.
    async fn of(req: &Request, call: &Call<'_>) -> Result<Self> {
        let range = range(req)?;
        let route = call.route_filter(req).await?.map(|route| route.id.to_string());
        call.app.entitlement_service.require_workspace_analytics(call.key.workspace_id).await?;
        Ok(Self { workspace: call.key.workspace_id.to_string(), route, range })
    }

    /// As the dashboard asks: a route's figures by the route alone, because it
    /// may have been in another workspace before.
    fn workspace(&self) -> Option<&str> {
        self.route.is_none().then_some(self.workspace.as_str())
    }

    fn stats(&self) -> StatsScope<'_> {
        StatsScope {
            owner_id: None,
            workspace_id: self.workspace(),
            route_id: self.route.as_deref(),
            from_date: Some(self.range.from),
            to_date: Some(self.range.to),
        }
    }
}

#[handler]
pub async fn totals(req: &mut Request, depot: &mut Depot) -> Reply {
    let call = Call::new(depot)?;
    let scope = Scope::of(req, &call).await?;
    let clicks = &call.app.click_aggregator;
    let (from, to) = (Some(scope.range.from), Some(scope.range.to));
    let (summary, daily) = tokio::join!(
        clicks.get_summary_stats(scope.stats()),
        clicks.get_daily_stats(None, scope.workspace(), scope.route.as_deref(), from, to),
    );
    let summary = summary.map_err(external)?;
    let by_day: HashMap<NaiveDate, _> = daily
        .map_err(external)?
        .into_iter()
        .filter_map(|d| Some((NaiveDate::parse_from_str(d.date.get(..10)?, "%Y-%m-%d").ok()?, d)))
        .collect();
    let daily: Vec<Value> = scope
        .range
        .days()
        .map(|day| {
            let (total, unique, bot) =
                by_day.get(&day).map_or((0, 0, 0), |d| (d.total_clicks, d.unique_clicks, d.bot_clicks));
            json!({ "date": day, "total_clicks": total, "unique_clicks": unique, "bot_clicks": bot })
        })
        .collect();
    Answer::ok(json!({
        "from": scope.range.from,
        "to": scope.range.to,
        "total_clicks": summary.total_clicks,
        "unique_clicks": summary.unique_clicks,
        "bot_clicks": summary.bot_clicks,
        "daily": daily,
    }))
}

#[handler]
pub async fn breakdown(req: &mut Request, depot: &mut Depot) -> Reply {
    let call = Call::new(depot)?;
    let kind: String = req.param("breakdown").unwrap_or_default();
    if !["geographic", "devices", "browsers", "sources", "route-performance"].contains(&kind.as_str()) {
        let message = format!("There is no breakdown '{kind}'. Use geographic, devices, browsers, sources or route-performance.");
        return Err(ApiError::new(crate::domain::entities::ErrorCode::NotFound, message).into());
    }
    let limit = number(req, "limit", DEFAULT_LIMIT, MAX_LIMIT)?;
    let scope = Scope::of(req, &call).await?;
    let clicks = &call.app.click_aggregator;
    let (workspace, route) = (scope.workspace(), scope.route.as_deref());
    let (from, to) = (Some(scope.range.from), Some(scope.range.to));
    let size = limit as usize;
    let data = match kind.as_str() {
        "geographic" => {
            let rows = clicks.get_geographic_stats(None, workspace, route, from, to).await.map_err(external)?;
            json!(top(rows.into_iter().map(|r| (r.country, r.total_clicks)), size))
        }
        "devices" => {
            let rows = clicks.get_device_stats(None, workspace, route, from, to).await.map_err(external)?;
            json!(top(rows.into_iter().map(|r| (r.device_family, r.total_clicks)), size))
        }
        "browsers" => {
            let rows = clicks.get_browser_stats(None, workspace, route, from, to).await.map_err(external)?;
            json!(top(rows.into_iter().map(|r| (r.user_agent_family, r.total_clicks)), size))
        }
        "sources" => {
            let rows = clicks.get_sources_stats(scope.stats(), Some(limit as u32)).await.map_err(external)?.sources;
            json!(top(rows.into_iter().map(|r| (Some(source_name(&r.source).to_string()), r.total_clicks)), size))
        }
        _ => {
            let route = route.and_then(|r| uuid::Uuid::parse_str(r).ok());
            let ranking = call.app.links().ranking(call.key.workspace_id, route, scope.range, limit as u32).await?;
            ranking.iter().map(|r| json!({ "id": r.id, "short_url": r.short_url, "clicks": r.clicks })).collect()
        }
    };
    Answer::ok(json!({ "from": scope.range.from, "to": scope.range.to, "data": data }))
}

/// `direct`, an app's name or a host, instead of how clicks are stored.
fn source_name(stored: &str) -> &str {
    if stored == "_direct" { "direct" } else { stored.strip_prefix("app:").unwrap_or(stored) }
}

#[handler]
pub async fn conversion(req: &mut Request, depot: &mut Depot) -> Reply {
    let call = Call::new(depot)?;
    let (workspace, user) = (call.key.workspace_id, &call.key.user_id);
    let range = range(req)?;
    call.app.entitlement_service.require_workspace_flag(workspace, EntitlementKey::Conversions).await?;
    let conversion = super::workspace::conversion(&call, &id(req)).await?;
    let route = call.route_filter(req).await?;
    let params = StatsParams {
        from: Some(range.from),
        to: Some(range.to),
        route_id: route.map(|route| route.id.to_string()),
        ..Default::default()
    };
    let stats = call.app.conversion_stats_service.stats(workspace, conversion.id, "summary", &params, user).await?;
    let figures = &stats["current"];
    let revenue: Vec<Value> = figures["currencies"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|c| {
            json!({
                "currency": c["currency"],
                "conversions": c["conversions"],
                "net_revenue": c["net_revenue"],
                "average_value": c["average_value"],
            })
        })
        .collect();
    Answer::ok(json!({
        "from": range.from,
        "to": range.to,
        "conversions": figures["conversions"],
        "clicks": figures["clicks"],
        "converting_clicks": figures["converting_clicks"],
        "conversion_rate": figures["rate"],
        "revenue": revenue,
    }))
}
