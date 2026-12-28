//! What each MCP tool does, as plain functions over [`ToolCtx`]. The
//! `#[tool]` wrappers in `server.rs` add the schema, tracing and error mapping.
//!
//! Every tool goes through the same application services and access checks as
//! the dashboard's REST endpoints.

use std::collections::HashMap;

use rmcp::model::CallToolResult;
use rmcp::schemars::{self, JsonSchema};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use uuid::Uuid;

use super::ToolCtx;
use crate::application::links::rules::{self, LinkRule};
use crate::application::links::{
    check_destination, clean_tags, entries_message, short_url, status_filter, status_of, top, BatchError, DateRange, DomainRef,
    LinkChange, LinkDraft, MAX_BATCH, MAX_PAGE_SIZE,
};
use crate::application::services::{personal_workspace_id, require_workspace_member, AnalyticsAccess, StatsParams};
use crate::domain::entities::{ApiError, EntitlementKey, EntitlementValue, ErrorCode, Route};
use crate::domain::traits::RouteFilters;

pub type ToolResult = Result<CallToolResult, ApiError>;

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
        let (status, blocked_reason) = status_of(route);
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
    let names = ctx.app.links().domain_names(routes).await?;
    Ok(routes
        .iter()
        .map(|r| LinkView::new(r, r.domain_id.and_then(|d| names.get(&d)).map(String::as_str)))
        .collect())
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
    let domains: Vec<Value> = ctx
        .app
        .links()
        .usable_domains(workspace)
        .await?
        .into_iter()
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
    let status = args.status.as_deref().filter(|s| !s.trim().is_empty()).map(status_filter).transpose()?;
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
        "top_countries": top(geo.into_iter().map(|g| (g.country, g.total_clicks)), TOP_N),
        "top_devices": top(devices.into_iter().map(|d| (d.device_family, d.total_clicks)), TOP_N),
        "top_browsers": top(browsers.into_iter().map(|b| (b.user_agent_family, b.total_clicks)), TOP_N),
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
    let links: Vec<Value> = ctx
        .app
        .links()
        .ranking(workspace, None, range, limit)
        .await?
        .into_iter()
        .map(|l| {
            json!({
                "link_id": l.id,
                "short_url": l.short_url,
                "clicks": l.clicks,
                "unique_visitors": l.unique_visitors,
                "bot_clicks": l.bot_clicks,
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

// ---------------------------------------------------------------------------
// Writes
// ---------------------------------------------------------------------------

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

impl From<NewLink> for LinkDraft {
    fn from(link: NewLink) -> Self {
        Self { destination: link.destination, domain: DomainRef::Id(link.domain_id), path: link.path, tags: link.tags }
    }
}

pub async fn create_link(ctx: &ToolCtx, args: CreateLinkArgs) -> ToolResult {
    let workspace = resolve_workspace(ctx, args.workspace_id.as_deref()).await?;
    let policy = args.rules.as_deref().map(|r| rules::policy_for(r, check_destination)).transpose()?;
    let (created, domain) = ctx.app.links().create(args.link.into(), policy, workspace, &ctx.user.id).await?;
    ok(LinkView::new(&created, Some(&domain)))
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
    let drafts = args.links.into_iter().map(Into::into).collect();
    let created = match ctx.app.links().create_many(drafts, workspace, &ctx.user.id).await {
        Ok(created) => created,
        Err(BatchError::Request(e)) => return Err(e),
        Err(BatchError::Entries(entries)) => {
            return Ok(CallToolResult::structured_error(json!({
                "code": "VALIDATION_ERROR",
                "message": entries_message(&entries),
                "entries": entries,
            })));
        }
    };
    let links: Vec<LinkView> = created.iter().map(|(r, domain)| LinkView::new(r, domain.as_deref())).collect();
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
    let change = LinkChange { destination, tags: args.tags.map(clean_tags), policy };
    let saved = ctx.app.links().update(&existing, change, &ctx.user.id).await?;
    let view = link_views(ctx, std::slice::from_ref(&saved)).await?.pop();
    ok(view)
}
