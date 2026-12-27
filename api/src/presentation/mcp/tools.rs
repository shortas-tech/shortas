//! What each MCP tool does, as plain functions over [`ToolCtx`]. The
//! `#[tool]` wrappers in `server.rs` add the schema, tracing and error mapping.
//!
//! Every tool goes through the same application services and access checks as
//! the dashboard's REST endpoints.

use std::collections::{BTreeMap, HashMap, HashSet};

use chrono::{Duration, NaiveDate, Utc};
use rmcp::model::CallToolResult;
use rmcp::schemars::{self, JsonSchema};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use uuid::Uuid;

use super::rules::{self, LinkRule};
use super::ToolCtx;
use crate::application::services::{personal_workspace_id, require_workspace_member, AnalyticsAccess, StatsParams};
use crate::domain::entities::{
    ApiError, BlockedReason, DomainVerificationStatus, EntitlementKey, EntitlementValue, ErrorCode, Route,
    RouteDomain, RouteStatus,
};
use crate::domain::traits::RouteFilters;

pub type ToolResult = Result<CallToolResult, ApiError>;

/// Most results one page of `search_links` returns.
pub const MAX_PAGE_SIZE: i32 = 100;
/// Longest date range an analytics tool accepts, in days.
const MAX_RANGE_DAYS: i64 = 366;
/// Default date range of analytics tools, in days.
const DEFAULT_RANGE_DAYS: i64 = 30;
/// Entries in each stats breakdown.
const TOP_N: usize = 10;

pub const NOT_SET_UP: &str = "Your Shortas account is not set up yet. Open the Shortas dashboard once to set it up, \
then try again, or pass a workspace_id from list_workspaces.";

pub const MCP_NOT_IN_PLAN: &str = "Your Shortas plan does not include using Shortas from AI assistants (MCP). \
Upgrade to Pro or Agency in the Shortas dashboard to use these tools.";

/// Refused with upgrade required unless the caller's own plan includes the
/// `mcp` entitlement. Checked on every tool call, so a client can still connect
/// and list tools, and the agent can tell the user why calls fail.
pub async fn require_mcp(ctx: &ToolCtx) -> Result<(), ApiError> {
    if ctx.app.entitlement_service.resolve(&ctx.user.id).await?.enabled(EntitlementKey::Mcp) {
        return Ok(());
    }
    let mut err = ApiError::upgrade_required(EntitlementKey::Mcp.as_str(), json!(false), None);
    err.message = MCP_NOT_IN_PLAN.to_string();
    Err(err)
}

/// Runs `call` only once [`require_mcp`] allows it.
pub async fn gated(ctx: &ToolCtx, call: impl std::future::Future<Output = ToolResult>) -> ToolResult {
    require_mcp(ctx).await?;
    call.await
}

fn ok(value: impl Serialize) -> ToolResult {
    let value = serde_json::to_value(value).map_err(|e| ApiError::internal(e.to_string()))?;
    Ok(CallToolResult::structured(value))
}

fn parse_uuid(value: &str, what: &str) -> Result<Uuid, ApiError> {
    Uuid::parse_str(value.trim()).map_err(|_| ApiError::validation(format!("Invalid {what}: '{value}'")))
}

// ---------------------------------------------------------------------------
// Shared lookups
// ---------------------------------------------------------------------------

/// The workspace a call acts in: the given one, if the user belongs to it, or
/// else their personal workspace. A user without a personal workspace yet is
/// told to open the dashboard; nothing is created here.
pub async fn resolve_workspace(ctx: &ToolCtx, workspace_id: Option<&str>) -> Result<Uuid, ApiError> {
    match workspace_id.map(str::trim).filter(|w| !w.is_empty()) {
        Some(wid) => require_workspace_member(ctx.app.workspace_repo.as_ref(), wid, &ctx.user.id).await,
        None => personal_workspace_id(ctx.app.workspace_repo.as_ref(), &ctx.user.id)
            .await?
            .ok_or_else(|| ApiError::new(ErrorCode::UnprocessableEntity, NOT_SET_UP)),
    }
}

/// A link the user can read. One they cannot read is reported as not found,
/// so the tool reveals nothing about links in other accounts.
pub async fn load_link(ctx: &ToolCtx, link_id: &str) -> Result<Route, ApiError> {
    let id = parse_uuid(link_id, "link_id")?;
    match ctx.app.route_service.get_by_id(id, &ctx.user.id).await {
        Err(e) if matches!(e.code, ErrorCode::Forbidden | ErrorCode::NotFound) => Err(ApiError::not_found("Link", link_id)),
        other => other,
    }
}

async fn domain_names(ctx: &ToolCtx, routes: &[Route]) -> Result<HashMap<Uuid, String>, ApiError> {
    let ids: Vec<Uuid> = routes.iter().filter_map(|r| r.domain_id).collect::<HashSet<_>>().into_iter().collect();
    if ids.is_empty() {
        return Ok(HashMap::new());
    }
    Ok(ctx.app.domain_repo.get_by_ids(&ids).await?.into_iter().map(|d| (d.id, d.name)).collect())
}

pub fn short_url(domain: &str, link: &str) -> String {
    format!("https://{domain}/{link}")
}

/// A link as tools return it.
#[derive(Debug, Serialize)]
pub struct LinkView {
    pub id: Uuid,
    pub short_url: Option<String>,
    pub domain: Option<String>,
    pub domain_id: Option<Uuid>,
    pub path: String,
    pub destination: Option<String>,
    pub tags: Vec<String>,
    /// `active`, or `blocked` when the safety check blocked the destination.
    pub status: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub blocked_reason: Option<String>,
    /// The owner's plan suspended the link; it redirects to a notice page.
    pub suspended_by_plan: bool,
    pub workspace_id: Option<String>,
    /// Conditional rules, checked in order; the first match sends the click to its destination, and clicks
    /// that match none go to `destination`. Left out when the link has none.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub rules: Vec<Value>,
}

impl LinkView {
    pub fn new(route: &Route, domain: Option<&str>) -> Self {
        let (status, blocked_reason) = match &route.status {
            RouteStatus::Active => ("active", None),
            RouteStatus::Blocked(BlockedReason::Reasoned(reason)) => ("blocked", Some(reason.clone())),
            RouteStatus::Blocked(BlockedReason::Unknown) => ("blocked", None),
        };
        Self {
            id: route.id,
            short_url: domain.map(|d| short_url(d, &route.link)),
            domain: domain.map(str::to_string),
            domain_id: route.domain_id,
            path: route.link.clone(),
            destination: route.dest.clone(),
            tags: route.properties.tags.clone().unwrap_or_default(),
            status,
            blocked_reason,
            suspended_by_plan: route.suspended_by_plan,
            workspace_id: route.properties.workspace_id.clone(),
            rules: rules::rule_views(&route.policy),
        }
    }
}

pub async fn link_views(ctx: &ToolCtx, routes: &[Route]) -> Result<Vec<LinkView>, ApiError> {
    let names = domain_names(ctx, routes).await?;
    Ok(routes
        .iter()
        .map(|r| LinkView::new(r, r.domain_id.and_then(|d| names.get(&d)).map(String::as_str)))
        .collect())
}

/// An inclusive date range; the last 30 days by default.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DateRange {
    pub from: NaiveDate,
    pub to: NaiveDate,
}

impl DateRange {
    pub fn parse(from: Option<&str>, to: Option<&str>) -> Result<Self, ApiError> {
        let date = |value: &str, name: &str| {
            NaiveDate::parse_from_str(value.trim(), "%Y-%m-%d")
                .map_err(|_| ApiError::validation(format!("Invalid {name} '{value}': use YYYY-MM-DD")))
        };
        let to = match to {
            Some(v) => date(v, "to")?,
            None => Utc::now().date_naive(),
        };
        let from = match from {
            Some(v) => date(v, "from")?,
            None => to - Duration::days(DEFAULT_RANGE_DAYS - 1),
        };
        if from > to {
            return Err(ApiError::validation("from is after to"));
        }
        if (to - from).num_days() + 1 > MAX_RANGE_DAYS {
            return Err(ApiError::validation(format!("The date range is longer than {MAX_RANGE_DAYS} days")));
        }
        Ok(Self { from, to })
    }
}

fn analytics(ctx: &ToolCtx) -> AnalyticsAccess {
    AnalyticsAccess::new(
        ctx.app.route_repo.clone(),
        ctx.app.workspace_repo.clone(),
        ctx.app.entitlement_service.clone(),
    )
}

fn external(e: anyhow::Error) -> ApiError {
    ApiError::external_service(e.to_string())
}

// ---------------------------------------------------------------------------
// Discovery
// ---------------------------------------------------------------------------

pub async fn list_workspaces(ctx: &ToolCtx) -> ToolResult {
    let repo = &ctx.app.workspace_repo;
    let memberships: HashMap<Uuid, (String, bool)> = repo
        .list_memberships_by_user(&ctx.user.id)
        .await?
        .into_iter()
        .map(|m| (m.workspace_id, (m.role, m.suspended_by_plan)))
        .collect();
    let personal = personal_workspace_id(repo.as_ref(), &ctx.user.id).await?;
    let workspaces: Vec<Value> = repo
        .list_by_user(&ctx.user.id)
        .await?
        .into_iter()
        .map(|w| {
            let (role, membership_suspended) = memberships.get(&w.id).cloned().unwrap_or_default();
            json!({
                "id": w.id,
                "name": w.name,
                "role": role,
                "personal": personal == Some(w.id),
                "suspended_by_plan": w.suspended_by_plan || membership_suspended,
            })
        })
        .collect();
    ok(json!({ "workspaces": workspaces, "personal_workspace_id": personal }))
}

#[derive(Debug, Default, Deserialize, JsonSchema)]
pub struct WorkspaceArgs {
    /// Workspace ID from list_workspaces. Defaults to the personal workspace.
    pub workspace_id: Option<String>,
}

pub async fn list_domains(ctx: &ToolCtx, args: WorkspaceArgs) -> ToolResult {
    let workspace = resolve_workspace(ctx, args.workspace_id.as_deref()).await?;
    let owner = ctx.app.entitlement_service.owner_of(workspace).await?;
    let mut seen = HashSet::new();
    let domains: Vec<Value> = ctx
        .app
        .domain_repo
        .list_by_owner(&owner)
        .await?
        .into_iter()
        .chain(ctx.app.domain_repo.list_shared().await?)
        .filter(|d: &RouteDomain| d.can_use(&owner) && d.verification_status == DomainVerificationStatus::Verified)
        .filter(|d| seen.insert(d.id))
        .map(|d| json!({ "id": d.id, "host": d.name, "shared": d.is_shared, "status": "verified" }))
        .collect();
    ok(json!({ "workspace_id": workspace, "domains": domains }))
}

// ---------------------------------------------------------------------------
// Links
// ---------------------------------------------------------------------------

#[derive(Debug, Default, Deserialize, JsonSchema)]
pub struct SearchLinksArgs {
    /// Text to find in the short path or the destination URL. Omit to list all links.
    pub query: Option<String>,
    /// Workspace ID from list_workspaces. Defaults to the personal workspace.
    pub workspace_id: Option<String>,
    /// Only links with this status: "active" or "blocked".
    pub status: Option<String>,
    /// Page number, from 1.
    pub page: Option<i32>,
    /// Results per page, at most 100 (default 20).
    pub page_size: Option<i32>,
}

pub async fn search_links(ctx: &ToolCtx, args: SearchLinksArgs) -> ToolResult {
    let workspace = resolve_workspace(ctx, args.workspace_id.as_deref()).await?;
    let status = match args.status.as_deref().map(|s| s.trim().to_ascii_lowercase()) {
        None => None,
        Some(s) if s.is_empty() => None,
        Some(s) if s == "active" => Some("Active".to_string()),
        Some(s) if s == "blocked" => Some("Blocked".to_string()),
        Some(s) => return Err(ApiError::validation(format!("Invalid status '{s}': use active or blocked"))),
    };
    let page = args.page.unwrap_or(1).max(1);
    let page_size = args.page_size.unwrap_or(20).clamp(1, MAX_PAGE_SIZE);
    let filters = RouteFilters {
        status,
        workspace_id: Some(workspace.to_string()),
        search: args.query.map(|q| q.trim().to_string()).filter(|q| !q.is_empty()),
        ..Default::default()
    };
    let result = ctx.app.route_service.list(&ctx.user.id, page, page_size, filters).await?;
    let links = link_views(ctx, &result.items).await?;
    let more = (page as i64) * (page_size as i64) < result.total_count;
    ok(json!({
        "workspace_id": workspace,
        "links": links,
        "page": page,
        "page_size": page_size,
        "total": result.total_count,
        "next_page": if more { Some(page + 1) } else { None },
    }))
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct LinkArgs {
    /// Link ID, from search_links or create_link.
    pub link_id: String,
}

pub async fn get_link(ctx: &ToolCtx, args: LinkArgs) -> ToolResult {
    let route = load_link(ctx, &args.link_id).await?;
    let view = link_views(ctx, std::slice::from_ref(&route)).await?.pop();
    ok(view)
}

pub async fn get_qr_code(ctx: &ToolCtx, args: LinkArgs) -> ToolResult {
    let route = load_link(ctx, &args.link_id).await?;
    let owner = route.properties.owner_id.clone().unwrap_or_default();
    let saved = ctx
        .app
        .storage_service
        .get_qr_download_url(&owner, &route.id.to_string())
        .await
        .map_err(external)?;
    ok(match saved {
        Some(url) => json!({
            "link_id": route.id,
            "saved": true,
            "url": url.url,
            "format": "svg",
            "expires_at": url.expires_at,
        }),
        None => json!({
            "link_id": route.id,
            "saved": false,
            "message": "No QR code has been saved for this link. Design and save one in the Shortas dashboard; \
Shortas does not generate QR codes here.",
        }),
    })
}

// ---------------------------------------------------------------------------
// Analytics
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize, JsonSchema)]
pub struct LinkStatsArgs {
    /// Link ID, from search_links.
    pub link_id: String,
    /// First day, YYYY-MM-DD. Defaults to 29 days before `to`.
    pub from: Option<String>,
    /// Last day, YYYY-MM-DD. Defaults to today (UTC).
    pub to: Option<String>,
}

#[derive(Debug, Serialize, PartialEq)]
pub struct Count {
    pub name: String,
    pub clicks: i64,
}

/// Sums clicks per name and keeps the `TOP_N` largest, most first.
pub fn top(items: impl IntoIterator<Item = (Option<String>, i64)>) -> Vec<Count> {
    let mut sums: BTreeMap<String, i64> = BTreeMap::new();
    for (name, clicks) in items {
        *sums.entry(name.filter(|n| !n.is_empty()).unwrap_or_else(|| "Unknown".into())).or_default() += clicks;
    }
    let mut counts: Vec<Count> = sums.into_iter().map(|(name, clicks)| Count { name, clicks }).collect();
    counts.sort_by(|a, b| b.clicks.cmp(&a.clicks).then_with(|| a.name.cmp(&b.name)));
    counts.truncate(TOP_N);
    counts
}

pub async fn get_link_stats(ctx: &ToolCtx, args: LinkStatsArgs) -> ToolResult {
    let range = DateRange::parse(args.from.as_deref(), args.to.as_deref())?;
    let route = load_link(ctx, &args.link_id).await?;
    let route_id = route.id.to_string();
    // Access was checked by load_link; this applies the monthly_clicks gate.
    analytics(ctx).resolve_owner_filter(&ctx.user.id, Some(&route_id), &None).await?;

    let aggregator = &ctx.app.click_aggregator;
    let (from, to, rid) = (Some(range.from), Some(range.to), Some(route_id.as_str()));
    let (daily, geo, devices, browsers) = tokio::join!(
        aggregator.get_daily_stats(None, None, rid, from, to),
        aggregator.get_geographic_stats(None, None, rid, from, to),
        aggregator.get_device_stats(None, None, rid, from, to),
        aggregator.get_browser_stats(None, None, rid, from, to),
    );
    let daily = daily.map_err(external)?;
    let (geo, devices, browsers) = (geo.map_err(external)?, devices.map_err(external)?, browsers.map_err(external)?);

    let link = link_views(ctx, std::slice::from_ref(&route)).await?.pop();
    ok(json!({
        "link": link,
        "from": range.from,
        "to": range.to,
        "total_clicks": daily.iter().map(|d| d.total_clicks).sum::<i64>(),
        "unique_clicks": daily.iter().map(|d| d.unique_clicks).sum::<i64>(),
        "bot_clicks": daily.iter().map(|d| d.bot_clicks).sum::<i64>(),
        "daily": daily.iter().map(|d| json!({ "date": d.date, "clicks": d.total_clicks, "unique": d.unique_clicks })).collect::<Vec<_>>(),
        "top_countries": top(geo.into_iter().map(|g| (g.country, g.total_clicks))),
        "top_devices": top(devices.into_iter().map(|d| (d.device_family, d.total_clicks))),
        "top_browsers": top(browsers.into_iter().map(|b| (b.user_agent_family, b.total_clicks))),
    }))
}

#[derive(Debug, Default, Deserialize, JsonSchema)]
pub struct TopLinksArgs {
    /// Workspace ID from list_workspaces. Defaults to the personal workspace.
    pub workspace_id: Option<String>,
    /// First day, YYYY-MM-DD. Defaults to 29 days before `to`.
    pub from: Option<String>,
    /// Last day, YYYY-MM-DD. Defaults to today (UTC).
    pub to: Option<String>,
    /// How many links, at most 50 (default 10).
    pub limit: Option<u32>,
}

pub async fn get_workspace_top_links(ctx: &ToolCtx, args: TopLinksArgs) -> ToolResult {
    let range = DateRange::parse(args.from.as_deref(), args.to.as_deref())?;
    let workspace = resolve_workspace(ctx, args.workspace_id.as_deref()).await?;
    analytics(ctx).authorize_workspace(&ctx.user.id, &workspace.to_string()).await?;
    let limit = args.limit.unwrap_or(10).clamp(1, 50);
    let mut performance = ctx
        .app
        .click_aggregator
        .get_route_performance(None, Some(&workspace.to_string()), None, Some(range.from), Some(range.to), Some(limit))
        .await
        .map_err(external)?;
    performance.sort_by(|a, b| b.total_clicks.cmp(&a.total_clicks));
    performance.truncate(limit as usize);
    // The click store may not know paths and domains; the route table does.
    let ids: Vec<Uuid> = performance.iter().filter_map(|p| Uuid::parse_str(&p.route_id).ok()).collect();
    let infos: HashMap<String, (String, Option<String>)> = ctx
        .app
        .route_repo
        .get_route_info_by_ids(&ids)
        .await
        .unwrap_or_default()
        .into_iter()
        .map(|i| (i.id.to_string(), (i.link, i.domain_name)))
        .collect();
    let links: Vec<Value> = performance
        .into_iter()
        .map(|p| {
            let (path, domain) = match infos.get(&p.route_id) {
                Some((link, domain)) => (Some(link.clone()), domain.clone()),
                None => (p.route_name.clone(), p.route_domain_name.clone()),
            };
            let url = match (&domain, &path) {
                (Some(domain), Some(path)) => Some(short_url(domain, path)),
                _ => None,
            };
            json!({
                "link_id": p.route_id,
                "short_url": url,
                "clicks": p.total_clicks,
                "unique_visitors": p.unique_visitors,
                "bot_clicks": p.bot_clicks,
            })
        })
        .collect();
    ok(json!({ "workspace_id": workspace, "from": range.from, "to": range.to, "links": links }))
}

#[derive(Debug, Default, Deserialize, JsonSchema)]
pub struct ConversionSummaryArgs {
    /// Workspace ID from list_workspaces. Defaults to the link's workspace, or the personal workspace.
    pub workspace_id: Option<String>,
    /// Only this link's conversions.
    pub link_id: Option<String>,
    /// First day, YYYY-MM-DD. Defaults to 29 days before `to`.
    pub from: Option<String>,
    /// Last day, YYYY-MM-DD. Defaults to today (UTC).
    pub to: Option<String>,
}

pub async fn get_conversion_summary(ctx: &ToolCtx, args: ConversionSummaryArgs) -> ToolResult {
    let range = DateRange::parse(args.from.as_deref(), args.to.as_deref())?;
    let link = match &args.link_id {
        Some(id) => Some(load_link(ctx, id).await?),
        None => None,
    };
    let workspace_arg = args
        .workspace_id
        .clone()
        .or_else(|| link.as_ref().and_then(|l| l.properties.workspace_id.clone()));
    let workspace = resolve_workspace(ctx, workspace_arg.as_deref()).await?;
    ctx.app.entitlement_service.require_workspace_flag(workspace, EntitlementKey::Conversions).await?;
    let params = StatsParams { from: Some(range.from), to: Some(range.to), ..Default::default() };
    let stats = &ctx.app.conversion_stats_service;
    match link {
        Some(route) => {
            if route.properties.workspace_id.as_deref() != Some(workspace.to_string().as_str()) {
                return Err(ApiError::validation("The link is not in this workspace"));
            }
            let items = stats.route_summary(workspace, route.id, &params, &ctx.user.id).await?;
            ok(json!({ "workspace_id": workspace, "link_id": route.id, "from": range.from, "to": range.to, "conversions": items }))
        }
        None => {
            let summary = stats.workspace_summary(workspace, &params, &ctx.user.id).await?;
            ok(json!({ "workspace_id": workspace, "from": range.from, "to": range.to, "summary": summary }))
        }
    }
}

pub async fn get_plan_usage(ctx: &ToolCtx, args: WorkspaceArgs) -> ToolResult {
    let workspace = resolve_workspace(ctx, args.workspace_id.as_deref()).await?;
    let entitlements = &ctx.app.entitlement_service;
    let summary = entitlements.workspace_summary(workspace, &ctx.user.id).await?;
    let owner = entitlements.owner_of(workspace).await?;
    let plan = match ctx.app.plan_repo.user_plan(&owner).await? {
        Some(user_plan) => user_plan.plan,
        None => ctx.app.plan_repo.default_plan().await?,
    };
    let limit = |key: EntitlementKey| match summary.entitlements.value(key) {
        EntitlementValue::Limit(limit) => json!(limit),
        EntitlementValue::Flag(flag) => json!(flag),
    };
    ok(json!({
        "workspace_id": workspace,
        "plan": { "key": plan.key, "name": plan.name },
        "workspace_suspended_by_plan": summary.suspended,
        "limits": {
            "routes": {
                "limit": limit(EntitlementKey::Routes),
                "used": summary.route_usage.used,
                "suspended": summary.route_usage.suspended,
            },
            "monthly_clicks": {
                "limit": limit(EntitlementKey::MonthlyClicks),
                "used": summary.click_usage.used,
                "resets_at": summary.click_usage.resets_at,
            },
            "workspace_members": {
                "limit": limit(EntitlementKey::WorkspaceMembers),
                "used": summary.member_usage.used,
            },
        },
        "features": {
            "conversions": summary.entitlements.enabled(EntitlementKey::Conversions),
            "mcp": summary.entitlements.enabled(EntitlementKey::Mcp),
        },
        "note": "Limits are the workspace owner's; null means unlimited. Route usage counts all the owner's workspaces.",
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn date_range_defaults_to_the_last_30_days() {
        let range = DateRange::parse(None, Some("2026-03-31")).unwrap();
        assert_eq!(range.from, NaiveDate::from_ymd_opt(2026, 3, 2).unwrap());
        assert_eq!((range.to - range.from).num_days() + 1, 30);
        assert!(DateRange::parse(Some("2026-04-01"), Some("2026-03-31")).is_err());
        assert!(DateRange::parse(Some("2025-01-01"), Some("2026-03-31")).is_err());
        assert!(DateRange::parse(Some("31/03/2026"), None).is_err());
    }

    #[test]
    fn top_sums_by_name_and_keeps_ten() {
        let mut items: Vec<(Option<String>, i64)> = (0..15).map(|i| (Some(format!("c{i:02}")), i)).collect();
        items.push((None, 3));
        items.push((Some(String::new()), 4));
        items.push((Some("c00".into()), 100));
        let counts = top(items);
        assert_eq!(counts.len(), TOP_N);
        assert_eq!(counts[0], Count { name: "c00".into(), clicks: 100 });
        assert_eq!(counts[1], Count { name: "c14".into(), clicks: 14 });
        assert!(counts.iter().any(|c| c.name == "Unknown" && c.clicks == 7));
    }
}

// ---------------------------------------------------------------------------
// Writes
// ---------------------------------------------------------------------------

/// Most links one `bulk_create_links` call creates.
pub const MAX_BATCH: usize = 100;

#[derive(Debug, Clone, Deserialize, JsonSchema)]
pub struct NewLink {
    /// Where the link redirects: an absolute http(s) URL.
    pub destination: String,
    /// Domain ID from list_domains.
    pub domain_id: String,
    /// Custom short path, e.g. "spring-sale". Omit to generate one.
    pub path: Option<String>,
    /// Tags to organize the link.
    pub tags: Option<Vec<String>>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct CreateLinkArgs {
    #[serde(flatten)]
    pub link: NewLink,
    /// Workspace ID from list_workspaces. Defaults to the personal workspace.
    pub workspace_id: Option<String>,
    /// Conditional rules, at most 20, checked in order: a click goes to the destination of the first rule it
    /// matches, or to `destination` when it matches none. E.g. iOS visitors to the App Store, Android visitors
    /// to Google Play.
    pub rules: Option<Vec<LinkRule>>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct BulkCreateLinksArgs {
    /// The links to create, at most 100. All are created, or none.
    pub links: Vec<NewLink>,
    /// Workspace ID from list_workspaces, for every link. Defaults to the personal workspace.
    pub workspace_id: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct UpdateLinkArgs {
    /// Link ID, from search_links or create_link.
    pub link_id: String,
    /// New destination: an absolute http(s) URL.
    pub destination: Option<String>,
    /// New tags, replacing the current ones.
    pub tags: Option<Vec<String>>,
    /// New conditional rules, replacing all current ones (get_link shows them); an empty list removes them.
    /// Leave out to keep the current rules.
    pub rules: Option<Vec<LinkRule>>,
}

fn check_destination(destination: &str) -> Result<String, ApiError> {
    let trimmed = destination.trim();
    match url::Url::parse(trimmed) {
        Ok(url) if matches!(url.scheme(), "http" | "https") && url.host_str().is_some() => Ok(trimmed.to_string()),
        _ => Err(ApiError::validation(format!(
            "Invalid destination '{destination}': use an absolute http:// or https:// URL"
        ))),
    }
}

fn check_path(path: &str) -> Result<String, ApiError> {
    let path = path.trim().trim_start_matches('/');
    if path.is_empty() || path.chars().any(|c| c.is_whitespace() || matches!(c, '?' | '#')) {
        return Err(ApiError::validation(format!(
            "Invalid path '{path}': use a non-empty path without spaces, '?' or '#'"
        )));
    }
    Ok(path.to_ascii_lowercase())
}

fn clean_tags(tags: Option<Vec<String>>) -> Option<Vec<String>> {
    tags.map(|tags| tags.into_iter().map(|t| t.trim().to_string()).filter(|t| !t.is_empty()).collect())
}

/// Checks one entry and turns it into a route in `workspace`. The path, when
/// none is given, is generated later.
async fn new_route(ctx: &ToolCtx, link: NewLink, workspace: Uuid, owner: &str) -> Result<(Route, RouteDomain), ApiError> {
    let destination = check_destination(&link.destination)?;
    let domain_id = parse_uuid(&link.domain_id, "domain_id")?;
    let domain = ctx
        .app
        .domain_repo
        .get_by_id(domain_id)
        .await?
        .filter(|d| d.can_use(owner))
        .ok_or_else(|| ApiError::not_found("Domain", &link.domain_id))?;
    let path = link.path.as_deref().map(check_path).transpose()?.unwrap_or_default();
    let mut route = Route::new(
        "main".into(),
        path,
        Some(destination),
        crate::domain::entities::RouteProperties {
            workspace_id: Some(workspace.to_string()),
            domain_id: Some(domain_id.to_string()),
            tags: clean_tags(link.tags),
            ..Default::default()
        },
    );
    route.domain_id = Some(domain_id);
    Ok((route, domain))
}

pub async fn create_link(ctx: &ToolCtx, args: CreateLinkArgs) -> ToolResult {
    let workspace = resolve_workspace(ctx, args.workspace_id.as_deref()).await?;
    let owner = ctx.app.entitlement_service.owner_of(workspace).await?;
    let (mut route, domain) = new_route(ctx, args.link, workspace, &owner).await?;
    if let Some(rules) = &args.rules {
        route.policy = rules::policy_for(rules, check_destination)?;
    }
    let created = ctx.app.route_service.create(route, &ctx.user.id).await?;
    ok(LinkView::new(&created, Some(&domain.name)))
}

pub async fn bulk_create_links(ctx: &ToolCtx, args: BulkCreateLinksArgs) -> ToolResult {
    if args.links.is_empty() {
        return Err(ApiError::validation("Give at least one link"));
    }
    if args.links.len() > MAX_BATCH {
        return Err(ApiError::validation(format!(
            "At most {MAX_BATCH} links per call ({} given); split the batch. No link was created.",
            args.links.len()
        )));
    }
    let workspace = resolve_workspace(ctx, args.workspace_id.as_deref()).await?;
    let owner = ctx.app.entitlement_service.owner_of(workspace).await?;

    // Check every entry first, so the errors name all failing entries.
    let mut entries = Vec::with_capacity(args.links.len());
    let mut failures: Vec<Value> = Vec::new();
    for (index, link) in args.links.into_iter().enumerate() {
        match new_route(ctx, link, workspace, &owner).await {
            Ok(entry) => entries.push((index, entry)),
            Err(e) => failures.push(json!({ "index": index, "code": e.code.as_str(), "message": e.message })),
        }
    }

    // Custom paths must be free on their domain and unique within the batch.
    let mut taken: HashMap<Uuid, HashSet<String>> = HashMap::new();
    let mut by_domain: HashMap<Uuid, Vec<String>> = HashMap::new();
    for (_, (route, domain)) in &entries {
        if !route.link.is_empty() {
            by_domain.entry(domain.id).or_default().push(route.link.clone());
        }
    }
    for (domain_id, links) in &by_domain {
        let existing = ctx.app.route_repo.find_existing_links(*domain_id, links).await?;
        taken.entry(*domain_id).or_default().extend(existing);
    }
    let mut in_batch: HashSet<(Uuid, String)> = HashSet::new();
    for (index, (route, domain)) in &entries {
        if route.link.is_empty() {
            continue;
        }
        let conflict = if taken.get(&domain.id).is_some_and(|t| t.contains(&route.link)) {
            Some(format!("Link '{}' already exists on {}", route.link, domain.name))
        } else if !in_batch.insert((domain.id, route.link.clone())) {
            Some(format!("Link '{}' on {} appears more than once in this batch", route.link, domain.name))
        } else {
            None
        };
        if let Some(message) = conflict {
            failures.push(json!({ "index": index, "code": "CONFLICT", "message": message }));
        }
    }
    if !failures.is_empty() {
        failures.sort_by_key(|f| f["index"].as_u64());
        return Ok(CallToolResult::structured_error(json!({
            "code": "VALIDATION_ERROR",
            "message": format!("{} of the links cannot be created, so none was. Fix the entries listed by index and try again.", failures.len()),
            "entries": failures,
        })));
    }

    // Generate the missing paths, avoiding ones taken earlier in the batch.
    for (_, (route, domain)) in &mut entries {
        if !route.link.is_empty() {
            continue;
        }
        let mut attempts = 0;
        route.link = loop {
            let candidate = ctx.app.route_service.suggest_link(domain.id).await?;
            if in_batch.insert((domain.id, candidate.clone())) {
                break candidate;
            }
            attempts += 1;
            if attempts >= 10 {
                return Err(ApiError::internal("Could not generate unique paths for the batch"));
            }
        };
    }

    let names: HashMap<Uuid, String> = entries.iter().map(|(_, (_, d))| (d.id, d.name.clone())).collect();
    let routes: Vec<Route> = entries.into_iter().map(|(_, (route, _))| route).collect();
    let created = ctx.app.route_service.bulk_create(routes, &ctx.user.id).await?;
    let links: Vec<LinkView> = created
        .iter()
        .map(|r| LinkView::new(r, r.domain_id.and_then(|d| names.get(&d)).map(String::as_str)))
        .collect();
    ok(json!({ "workspace_id": workspace, "created": links.len(), "links": links }))
}

pub async fn update_link(ctx: &ToolCtx, args: UpdateLinkArgs) -> ToolResult {
    if args.destination.is_none() && args.tags.is_none() && args.rules.is_none() {
        return Err(ApiError::validation("Give a new destination, tags or rules"));
    }
    let destination = args.destination.as_deref().map(check_destination).transpose()?;
    let policy = args.rules.as_deref().map(|r| rules::policy_for(r, check_destination)).transpose()?;
    let existing = load_link(ctx, &args.link_id).await?;
    if policy.is_some() && !rules::rules_editable(&existing.policy) {
        return Err(ApiError::validation(format!(
            "This link uses {} routing, set up outside these tools; its rules cannot be changed here",
            existing.policy.policy_type()
        )));
    }
    // Start from the stored link so everything not given, status included, stays as it is.
    let mut updated = existing.clone();
    if let Some(destination) = destination {
        updated.dest = Some(destination);
    }
    if let Some(tags) = clean_tags(args.tags) {
        updated.properties.tags = Some(tags);
    }
    if let Some(policy) = policy {
        updated.policy = policy;
    }
    let saved = ctx.app.route_service.update(existing.id, updated, &ctx.user.id).await?;
    let view = link_views(ctx, std::slice::from_ref(&saved)).await?.pop();
    ok(view)
}
