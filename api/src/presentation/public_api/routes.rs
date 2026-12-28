//! Routes: list, read, create, edit and delete.

use salvo::prelude::*;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use uuid::Uuid;

use super::answer::Page;
use super::{id, Answer, Call, Reply};
use crate::application::links::rules::{link_rules, policy_for, LinkRule, Weekday};
use crate::application::links::{
    check_destination, clean_tags, short_url, status_filter, status_of, BatchError, DomainRef, EntryError, LinkChange,
    LinkDraft, MAX_BATCH,
};
use crate::domain::entities::{ApiError, Result, Route, RoutingPolicy};
use crate::domain::traits::RouteFilters;

/// Largest request body: 100 routes with long destinations fit.
const MAX_BODY: usize = 1024 * 1024;

/// A route in answers.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct RouteView {
    id: Uuid,
    short_url: Option<String>,
    domain: Option<String>,
    path: String,
    destination: Option<String>,
    tags: Vec<String>,
    rules: Vec<Rule>,
    /// `other` when the route's routing can't be expressed as rules.
    #[serde(skip_serializing_if = "Option::is_none")]
    routing: Option<&'static str>,
    status: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    blocked_reason: Option<String>,
    suspended_by_plan: bool,
}

impl RouteView {
    fn new(route: &Route, domain: Option<&str>) -> Self {
        let (status, blocked_reason) = status_of(route);
        let rules = link_rules(&route.policy);
        Self {
            id: route.id,
            short_url: domain.map(|d| short_url(d, &route.link)),
            domain: domain.map(str::to_string),
            path: route.link.clone(),
            destination: route.dest.clone(),
            tags: route.properties.tags.clone().unwrap_or_default(),
            routing: rules.is_none().then_some("other"),
            rules: rules.unwrap_or_default().into_iter().map(Into::into).collect(),
            status,
            blocked_reason,
            suspended_by_plan: route.suspended_by_plan,
        }
    }
}

/// A [`LinkRule`] as this API writes it: camel case, and unknown fields are
/// refused.
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Rule {
    destination: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    countries: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    languages: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    operating_systems: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    browsers: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    devices: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    days_of_week: Option<Vec<Weekday>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    days_of_month: Option<Vec<u8>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    dates: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    percent: Option<u8>,
}

macro_rules! same_fields {
    ($from:ident => $to:ident) => {
        impl From<$from> for $to {
            fn from(r: $from) -> Self {
                Self {
                    destination: r.destination,
                    countries: r.countries,
                    languages: r.languages,
                    operating_systems: r.operating_systems,
                    browsers: r.browsers,
                    devices: r.devices,
                    days_of_week: r.days_of_week,
                    days_of_month: r.days_of_month,
                    dates: r.dates,
                    percent: r.percent,
                }
            }
        }
    };
}
same_fields!(Rule => LinkRule);
same_fields!(LinkRule => Rule);

/// Errors about rules name the fields as the MCP tools do.
const RULE_FIELDS: [(&str, &str); 3] =
    [("operating_systems", "operatingSystems"), ("days_of_week", "daysOfWeek"), ("days_of_month", "daysOfMonth")];

fn policy(rules: Vec<Rule>) -> Result<RoutingPolicy> {
    let rules: Vec<LinkRule> = rules.into_iter().map(Into::into).collect();
    policy_for(&rules, check_destination).map_err(|mut e| {
        for (theirs, ours) in RULE_FIELDS {
            e.message = e.message.replace(theirs, ours);
        }
        e
    })
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct CreateBody {
    destination: String,
    domain: String,
    path: Option<String>,
    tags: Option<Vec<String>>,
    rules: Option<Vec<Rule>>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct BatchBody {
    /// Read one by one, so that errors can name the entry.
    routes: Vec<Value>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct BatchEntry {
    destination: String,
    domain: String,
    path: Option<String>,
    tags: Option<Vec<String>>,
}

impl From<BatchEntry> for LinkDraft {
    fn from(e: BatchEntry) -> Self {
        Self { destination: e.destination, domain: DomainRef::Host(e.domain), path: e.path, tags: e.tags }
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct UpdateBody {
    destination: Option<String>,
    tags: Option<Vec<String>>,
    rules: Option<Vec<Rule>>,
}

async fn body<T: DeserializeOwned>(req: &mut Request) -> Result<T> {
    let bytes = req
        .payload_with_max_size(MAX_BODY)
        .await
        .map_err(|_| ApiError::validation("The request body could not be read, or is larger than 1 MB"))?;
    serde_json::from_slice(bytes).map_err(|e| ApiError::validation(format!("Invalid request body: {e}")))
}

async fn view(call: &Call<'_>, route: &Route) -> Result<RouteView> {
    let names = call.app.links().domain_names(std::slice::from_ref(route)).await?;
    Ok(RouteView::new(route, route.domain_id.and_then(|d| names.get(&d)).map(String::as_str)))
}

#[handler]
pub async fn list(req: &mut Request, depot: &mut Depot) -> Reply {
    let call = Call::new(depot)?;
    let page = Page::of(req)?;
    let filters = RouteFilters {
        status: req.query::<String>("status").as_deref().map(status_filter).transpose()?,
        workspace_id: Some(call.key.workspace_id.to_string()),
        search: req.query::<String>("search").map(|s| s.trim().to_string()).filter(|s| !s.is_empty()),
        ..Default::default()
    };
    let found = call.app.route_service.list(&call.key.user_id, page.page, page.size, filters).await?;
    let names = call.app.links().domain_names(&found.items).await?;
    let routes = found.items.iter().map(|r| RouteView::new(r, r.domain_id.and_then(|d| names.get(&d)).map(String::as_str)));
    page.answer(routes.collect::<Vec<_>>(), found.total_count)
}

#[handler]
pub async fn read(req: &mut Request, depot: &mut Depot) -> Reply {
    let call = Call::new(depot)?;
    let route = call.route(&id(req)).await?;
    Answer::ok(view(&call, &route).await?)
}

#[handler]
pub async fn create(req: &mut Request, depot: &mut Depot) -> Reply {
    let new: CreateBody = body(req).await?;
    let call = Call::new(depot)?;
    let policy = new.rules.map(policy).transpose()?;
    let draft =
        LinkDraft { destination: new.destination, domain: DomainRef::Host(new.domain), path: new.path, tags: new.tags };
    let (route, domain) = call.app.links().create(draft, policy, call.key.workspace_id, &call.key.user_id).await?;
    Answer::created(RouteView::new(&route, Some(&domain)))
}

#[handler]
pub async fn create_many(req: &mut Request, depot: &mut Depot) -> Reply {
    let routes = body::<BatchBody>(req).await?.routes;
    let call = Call::new(depot)?;
    if routes.is_empty() || routes.len() > MAX_BATCH {
        let message = format!("Give 1 to {MAX_BATCH} routes ({} given). No route was created.", routes.len());
        return Err(ApiError::validation(message).into());
    }
    let (mut drafts, mut failures) = (Vec::new(), Vec::new());
    for (index, route) in routes.into_iter().enumerate() {
        match serde_json::from_value::<BatchEntry>(route) {
            Ok(entry) => drafts.push(entry.into()),
            Err(e) => failures.push(EntryError::new(index, ApiError::validation(e.to_string()))),
        }
    }
    if !failures.is_empty() {
        return Err(BatchError::Entries(failures).into());
    }
    let created = call.app.links().create_many(drafts, call.key.workspace_id, &call.key.user_id).await?;
    let routes: Vec<RouteView> = created.iter().map(|(route, domain)| RouteView::new(route, domain.as_deref())).collect();
    Answer::created(json!({ "data": routes }))
}

#[handler]
pub async fn update(req: &mut Request, depot: &mut Depot) -> Reply {
    let change: UpdateBody = body(req).await?;
    let call = Call::new(depot)?;
    if change.destination.is_none() && change.tags.is_none() && change.rules.is_none() {
        return Err(ApiError::validation("Give a new destination, tags or rules").into());
    }
    let change = LinkChange {
        destination: change.destination.as_deref().map(check_destination).transpose()?,
        tags: change.tags.map(clean_tags),
        policy: change.rules.map(policy).transpose()?,
    };
    let existing = call.route(&id(req)).await?;
    if change.policy.is_some() && link_rules(&existing.policy).is_none() {
        return Err(ApiError::validation(
            "This route's routing was set up in the dashboard in a way that rules can't express, so its rules can't be changed here",
        )
        .into());
    }
    let saved = call.app.links().update(&existing, change, &call.key.user_id).await?;
    Answer::ok(view(&call, &saved).await?)
}

#[handler]
pub async fn delete(req: &mut Request, depot: &mut Depot) -> Reply {
    let call = Call::new(depot)?;
    let route = call.route(&id(req)).await?;
    call.app.route_service.delete(route.id, &call.key.user_id).await?;
    Answer::empty()
}
