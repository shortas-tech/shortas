//! The key's workspace, its domains and its conversions.

use std::collections::HashMap;

use salvo::prelude::*;
use serde_json::{json, Value};
use uuid::Uuid;

use super::answer::Page;
use super::{id, Answer, Call, Reply};
use crate::domain::entities::{
    ApiError, Conversion, ConversionStatus, CountingMode, EntitlementKey, EntitlementValue, OptionExt, Result,
};

#[handler]
pub async fn read(depot: &mut Depot) -> Reply {
    let call = Call::new(depot)?;
    let workspace_id = call.key.workspace_id;
    let workspace =
        call.app.workspace_repo.get_by_id(workspace_id).await?.ok_or_not_found("Workspace", &workspace_id.to_string())?;
    let summary = call.app.entitlement_service.workspace_summary(workspace_id, &call.key.user_id).await?;
    let limit = |key| match summary.entitlements.value(key) {
        EntitlementValue::Limit(limit) => json!(limit),
        EntitlementValue::Flag(flag) => json!(flag),
    };
    Answer::ok(json!({
        "id": workspace_id,
        "name": workspace.name,
        "suspended_by_plan": summary.suspended,
        // Named like the `key` of a refusal for the plan.
        "limits": {
            "routes": { "limit": limit(EntitlementKey::Routes), "used": summary.route_usage.used },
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
        "features": { "conversions": summary.entitlements.enabled(EntitlementKey::Conversions) },
    }))
}

#[handler]
pub async fn list_domains(req: &mut Request, depot: &mut Depot) -> Reply {
    let call = Call::new(depot)?;
    let page = Page::of(req)?;
    let domains = call.app.links().usable_domains(call.key.workspace_id).await?;
    page.slice(domains.into_iter().map(|d| json!({ "domain": d.name, "shared": d.is_shared })).collect::<Vec<_>>())
}

/// A conversion of the key's workspace.
pub(super) async fn conversion(call: &Call<'_>, id: &str) -> Result<Conversion> {
    let uuid = Uuid::parse_str(id).map_err(|_| ApiError::not_found("Conversion", id))?;
    call.app.conversion_service.get(call.key.workspace_id, uuid, &call.key.user_id).await
}

/// Conversions as the public API shows them: without the secret key's hash or
/// anything needed only to set them up.
async fn views(call: &Call<'_>, conversions: Vec<Conversion>) -> Result<Vec<Value>> {
    let ids: Vec<Uuid> = conversions.iter().filter_map(|c| c.definition.domain_id).collect();
    let domains: HashMap<Uuid, String> =
        call.app.domain_repo.get_by_ids(&ids).await?.into_iter().map(|d| (d.id, d.name)).collect();
    Ok(conversions
        .into_iter()
        .map(|c| {
            let d = c.definition;
            let steps: Vec<Value> = d
                .steps
                .iter()
                .map(|s| json!({ "key": s.key, "name": s.name, "default_value": s.default_value.map(|v| v.normalize().to_string()) }))
                .collect();
            json!({
                "id": c.id,
                "name": d.name,
                "status": match c.status {
                    ConversionStatus::Draft => "draft",
                    ConversionStatus::Activating => "activating",
                    ConversionStatus::Active => "active",
                    ConversionStatus::Paused => "paused",
                    ConversionStatus::Archived => "archived",
                },
                "suspended_by_plan": c.suspended_by_plan,
                "currency": d.currency,
                "window_days": d.window_days,
                "counting": match d.counting {
                    CountingMode::OncePerClick => "once_per_click",
                    CountingMode::Every => "every",
                },
                "domain": d.domain_id.and_then(|id| domains.get(&id)),
                "steps": steps,
                "route_ids": d.route_filter,
            })
        })
        .collect())
}

#[handler]
pub async fn list_conversions(req: &mut Request, depot: &mut Depot) -> Reply {
    let call = Call::new(depot)?;
    let page = Page::of(req)?;
    let workspace = call.key.workspace_id;
    call.app.entitlement_service.require_workspace_flag(workspace, EntitlementKey::Conversions).await?;
    let conversions = call.app.conversion_service.list(workspace, &call.key.user_id).await?;
    page.slice(views(&call, conversions).await?)
}

#[handler]
pub async fn read_conversion(req: &mut Request, depot: &mut Depot) -> Reply {
    let call = Call::new(depot)?;
    call.app.entitlement_service.require_workspace_flag(call.key.workspace_id, EntitlementKey::Conversions).await?;
    let found = conversion(&call, &id(req)).await?;
    Answer::ok(views(&call, vec![found]).await?.pop())
}
