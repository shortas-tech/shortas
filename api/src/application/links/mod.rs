//! Links in the simple form that AI assistants (MCP) and customers' programs
//! (the public API) use: a destination, a path, tags and rules. Both surfaces
//! keep only their own arguments, answers and errors.

pub mod rules;

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;

use chrono::{Duration, NaiveDate, Utc};
use serde::Serialize;
use uuid::Uuid;

use crate::application::services::{check_new_route, EntitlementService, RouteService};
use crate::domain::entities::{
    ApiError, BlockedReason, DomainVerificationStatus, ErrorCode, Result, Route, RouteDomain, RouteProperties, RouteStatus,
    RoutingPolicy,
};
use crate::domain::traits::{DomainRepository, RouteRepository};
use crate::infrastructure::http_clients::ClickAggregatorClient;

/// Most links on one page of a list.
pub const MAX_PAGE_SIZE: i32 = 100;
/// Most links created at once.
pub const MAX_BATCH: usize = 100;
/// Longest date range of statistics, in days.
const MAX_RANGE_DAYS: i64 = 366;
/// Default date range of statistics, in days.
const DEFAULT_RANGE_DAYS: i64 = 30;

pub fn short_url(domain: &str, link: &str) -> String {
    format!("https://{domain}/{link}")
}

/// `active`, or `blocked` with the reason if one is known.
pub fn status_of(route: &Route) -> (&'static str, Option<String>) {
    match &route.status {
        RouteStatus::Active => ("active", None),
        RouteStatus::Blocked(BlockedReason::Reasoned(reason)) => ("blocked", Some(reason.clone())),
        RouteStatus::Blocked(BlockedReason::Unknown) => ("blocked", None),
    }
}

/// The stored form of a status to filter by.
pub fn status_filter(status: &str) -> Result<String> {
    match status.trim().to_ascii_lowercase().as_str() {
        "active" => Ok("Active".into()),
        "blocked" => Ok("Blocked".into()),
        s => Err(ApiError::validation(format!("Invalid status '{s}': use active or blocked"))),
    }
}

pub fn check_destination(destination: &str) -> Result<String> {
    let trimmed = destination.trim();
    match url::Url::parse(trimmed) {
        Ok(url) if matches!(url.scheme(), "http" | "https") && url.host_str().is_some() => Ok(trimmed.to_string()),
        _ => Err(ApiError::validation(format!(
            "Invalid destination '{destination}': use an absolute http:// or https:// URL"
        ))),
    }
}

fn check_path(path: &str) -> Result<String> {
    let path = path.trim().trim_start_matches('/');
    if path.is_empty() || path.chars().any(|c| c.is_whitespace() || matches!(c, '?' | '#')) {
        return Err(ApiError::validation(format!(
            "Invalid path '{path}': use a non-empty path without spaces, '?' or '#'"
        )));
    }
    Ok(path.to_ascii_lowercase())
}

pub fn clean_tags(tags: Vec<String>) -> Vec<String> {
    tags.into_iter().map(|t| t.trim().to_string()).filter(|t| !t.is_empty()).collect()
}

/// An inclusive date range; the last 30 days by default.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DateRange {
    pub from: NaiveDate,
    pub to: NaiveDate,
}

impl DateRange {
    pub fn parse(from: Option<&str>, to: Option<&str>) -> Result<Self> {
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

    /// Every day of the range, in order.
    pub fn days(self) -> impl Iterator<Item = NaiveDate> {
        self.from.iter_days().take_while(move |day| *day <= self.to)
    }
}

#[derive(Debug, Serialize, PartialEq)]
pub struct Count {
    pub name: String,
    pub clicks: i64,
}

/// Sums clicks per name and keeps the `limit` largest, most first.
pub fn top(items: impl IntoIterator<Item = (Option<String>, i64)>, limit: usize) -> Vec<Count> {
    let mut sums: BTreeMap<String, i64> = BTreeMap::new();
    for (name, clicks) in items {
        *sums.entry(name.filter(|n| !n.is_empty()).unwrap_or_else(|| "Unknown".into())).or_default() += clicks;
    }
    let mut counts: Vec<Count> = sums.into_iter().map(|(name, clicks)| Count { name, clicks }).collect();
    counts.sort_by(|a, b| b.clicks.cmp(&a.clicks).then_with(|| a.name.cmp(&b.name)));
    counts.truncate(limit);
    counts
}

/// How a request names the domain of a new link.
#[derive(Debug, Clone)]
pub enum DomainRef {
    Id(String),
    Host(String),
}

/// A link to create, as given.
#[derive(Debug, Clone)]
pub struct LinkDraft {
    pub destination: String,
    pub domain: DomainRef,
    /// Generated when there is none.
    pub path: Option<String>,
    pub tags: Option<Vec<String>>,
}

/// Why one link of a batch can't be created.
#[derive(Debug, Clone, Serialize)]
pub struct EntryError {
    /// Its position in the request, from 0.
    pub index: usize,
    pub code: &'static str,
    pub message: String,
}

impl EntryError {
    pub fn new(index: usize, error: ApiError) -> Self {
        Self { index, code: error.code.as_str(), message: error.message }
    }
}

/// Why a batch wasn't created: some entries, or the request as a whole.
#[derive(Debug)]
pub enum BatchError {
    Entries(Vec<EntryError>),
    Request(ApiError),
}

impl From<ApiError> for BatchError {
    fn from(error: ApiError) -> Self {
        Self::Request(error)
    }
}

pub fn entries_message(entries: &[EntryError]) -> String {
    format!(
        "{} of the links cannot be created, so none was. Fix the entries listed by index and try again.",
        entries.len()
    )
}

/// What to change on a link. Everything else, status included, stays.
#[derive(Debug, Default)]
pub struct LinkChange {
    pub destination: Option<String>,
    pub tags: Option<Vec<String>>,
    pub policy: Option<RoutingPolicy>,
}

/// Clicks of one link in a ranking.
#[derive(Debug)]
pub struct RankedLink {
    pub id: String,
    pub short_url: Option<String>,
    pub clicks: i64,
    pub unique_visitors: i64,
    pub bot_clicks: i64,
}

/// Links in a workspace, with the same access checks and plan limits as the
/// dashboard, which are in [`RouteService`].
pub struct Links {
    pub routes: Arc<RouteService>,
    pub route_repo: Arc<dyn RouteRepository>,
    pub domain_repo: Arc<dyn DomainRepository>,
    pub entitlements: Arc<EntitlementService>,
    pub clicks: Arc<ClickAggregatorClient>,
}

impl Links {
    /// Host names of the links' domains, by domain ID.
    pub async fn domain_names(&self, routes: &[Route]) -> Result<HashMap<Uuid, String>> {
        let ids: Vec<Uuid> = routes.iter().filter_map(|r| r.domain_id).collect::<HashSet<_>>().into_iter().collect();
        if ids.is_empty() {
            return Ok(HashMap::new());
        }
        Ok(self.domain_repo.get_by_ids(&ids).await?.into_iter().map(|d| (d.id, d.name)).collect())
    }

    /// The verified domains new links in the workspace can use: its Owner's
    /// and the shared ones.
    pub async fn usable_domains(&self, workspace: Uuid) -> Result<Vec<RouteDomain>> {
        let owner = self.entitlements.owner_of(workspace).await?;
        let mut seen = HashSet::new();
        Ok(self
            .domain_repo
            .list_by_owner(&owner)
            .await?
            .into_iter()
            .chain(self.domain_repo.list_shared().await?)
            .filter(|d| d.can_use(&owner) && d.verification_status == DomainVerificationStatus::Verified)
            .filter(|d| seen.insert(d.id))
            .collect())
    }

    /// Checks one draft and turns it into a route in `workspace`. The path,
    /// when none is given, is generated later.
    async fn prepare(&self, draft: LinkDraft, workspace: Uuid, owner: &str) -> Result<(Route, RouteDomain)> {
        let destination = check_destination(&draft.destination)?;
        let (found, given) = match &draft.domain {
            DomainRef::Id(id) => {
                let uuid = Uuid::parse_str(id.trim())
                    .map_err(|_| ApiError::validation(format!("Invalid domain_id: '{id}'")))?;
                (self.domain_repo.get_by_id(uuid).await?, id)
            }
            DomainRef::Host(host) => (self.domain_repo.get_by_name(&host.trim().to_ascii_lowercase()).await?, host),
        };
        // One that exists but can't be used is reported like one that doesn't.
        let domain = found.filter(|d| d.can_use(owner)).ok_or_else(|| match &draft.domain {
            DomainRef::Id(_) => ApiError::not_found("Domain", given),
            DomainRef::Host(_) => {
                ApiError::new(ErrorCode::NotFound, format!("Domain '{given}' is not one this workspace can use"))
            }
        })?;
        let path = draft.path.as_deref().map(check_path).transpose()?.unwrap_or_default();
        let mut route = Route::new(
            "main".into(),
            path,
            Some(destination),
            RouteProperties {
                workspace_id: workspace,
                domain_id: Some(domain.id.to_string()),
                tags: draft.tags.map(clean_tags),
                ..Default::default()
            },
        );
        route.domain_id = Some(domain.id);
        Ok((route, domain))
    }

    /// Creates one link; returns it with its domain's host name.
    pub async fn create(&self, draft: LinkDraft, policy: Option<RoutingPolicy>, workspace: Uuid, user_id: &str) -> Result<(Route, String)> {
        let owner = self.entitlements.owner_of(workspace).await?;
        let (mut route, domain) = self.prepare(draft, workspace, &owner).await?;
        if let Some(policy) = policy {
            route.policy = policy;
        }
        Ok((self.routes.create(workspace, route, user_id).await?, domain.name))
    }

    /// Creates all of the links, or none and says which entries are at fault.
    pub async fn create_many(
        &self,
        drafts: Vec<LinkDraft>,
        workspace: Uuid,
        user_id: &str,
    ) -> std::result::Result<Vec<(Route, Option<String>)>, BatchError> {
        let owner = self.entitlements.owner_of(workspace).await?;

        // Check every entry first, so the errors name all failing entries.
        let mut entries = Vec::with_capacity(drafts.len());
        let mut failures: Vec<EntryError> = Vec::new();
        for (index, draft) in drafts.into_iter().enumerate() {
            let checked = self.prepare(draft, workspace, &owner).await.and_then(|entry| {
                check_new_route(&entry.0)?;
                Ok(entry)
            });
            match checked {
                Ok(entry) => entries.push((index, entry)),
                Err(e) => failures.push(EntryError::new(index, e)),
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
            let existing = self.route_repo.find_existing_links(*domain_id, links).await?;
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
                failures.push(EntryError::new(*index, ApiError::conflict(message)));
            }
        }
        if !failures.is_empty() {
            failures.sort_by_key(|f| f.index);
            return Err(BatchError::Entries(failures));
        }

        // Generate the missing paths, avoiding ones taken earlier in the batch.
        for (_, (route, domain)) in &mut entries {
            if !route.link.is_empty() {
                continue;
            }
            let mut attempts = 0;
            route.link = loop {
                let candidate = self.routes.suggest_link(domain.id).await?;
                if in_batch.insert((domain.id, candidate.clone())) {
                    break candidate;
                }
                attempts += 1;
                if attempts >= 10 {
                    return Err(ApiError::internal("Could not generate unique paths for the batch").into());
                }
            };
        }

        let names: HashMap<Uuid, String> = entries.iter().map(|(_, (_, d))| (d.id, d.name.clone())).collect();
        let routes: Vec<Route> = entries.into_iter().map(|(_, (route, _))| route).collect();
        let created = self.routes.bulk_create(workspace, routes, user_id).await?;
        Ok(created
            .into_iter()
            .map(|r| {
                let name = r.domain_id.and_then(|d| names.get(&d)).cloned();
                (r, name)
            })
            .collect())
    }

    /// Applies `change` to a stored link.
    pub async fn update(&self, existing: &Route, change: LinkChange, user_id: &str) -> Result<Route> {
        // Start from the stored link so everything not given, status included, stays as it is.
        let mut updated = existing.clone();
        if let Some(destination) = change.destination {
            updated.dest = Some(destination);
        }
        if let Some(tags) = change.tags {
            updated.properties.tags = Some(tags);
        }
        if let Some(policy) = change.policy {
            updated.policy = policy;
        }
        self.routes.update(existing.properties.workspace_id, existing.id, updated, user_id).await
    }

    /// The workspace's most clicked links, or only `link` of them.
    pub async fn ranking(&self, workspace: Uuid, link: Option<Uuid>, range: DateRange, limit: u32) -> Result<Vec<RankedLink>> {
        let only = link.map(|id| vec![id]);
        let mut performance = self
            .clicks
            .get_route_performance(None, Some(&workspace.to_string()), only.as_deref(), Some(range.from), Some(range.to), Some(limit))
            .await
            .map_err(|e| ApiError::external_service(e.to_string()))?;
        performance.sort_by(|a, b| b.total_clicks.cmp(&a.total_clicks));
        performance.truncate(limit as usize);
        // The click store may not know paths and domains; the route table does.
        let ids: Vec<Uuid> = performance.iter().filter_map(|p| Uuid::parse_str(&p.route_id).ok()).collect();
        let infos: HashMap<String, (String, Option<String>)> = self
            .route_repo
            .get_route_info_by_ids(&ids)
            .await
            .unwrap_or_default()
            .into_iter()
            .map(|i| (i.id.to_string(), (i.link, i.domain_name)))
            .collect();
        Ok(performance
            .into_iter()
            .map(|p| {
                let (path, domain) = match infos.get(&p.route_id) {
                    Some((link, domain)) => (Some(link.clone()), domain.clone()),
                    None => (p.route_name.clone(), p.route_domain_name.clone()),
                };
                RankedLink {
                    short_url: domain.zip(path).map(|(domain, path)| short_url(&domain, &path)),
                    id: p.route_id,
                    clicks: p.total_clicks,
                    unique_visitors: p.unique_visitors,
                    bot_clicks: p.bot_clicks,
                }
            })
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn date_range_defaults_to_the_last_30_days() {
        let range = DateRange::parse(None, Some("2026-03-31")).unwrap();
        assert_eq!(range.from, NaiveDate::from_ymd_opt(2026, 3, 2).unwrap());
        assert_eq!((range.to - range.from).num_days() + 1, 30);
        assert_eq!(range.days().count(), 30);
        assert!(DateRange::parse(Some("2026-04-01"), Some("2026-03-31")).is_err());
        assert!(DateRange::parse(Some("2025-01-01"), Some("2026-03-31")).is_err());
        assert!(DateRange::parse(Some("31/03/2026"), None).is_err());
    }

    #[test]
    fn top_sums_by_name_and_keeps_the_largest() {
        let mut items: Vec<(Option<String>, i64)> = (0..15).map(|i| (Some(format!("c{i:02}")), i)).collect();
        items.push((None, 3));
        items.push((Some(String::new()), 4));
        items.push((Some("c00".into()), 100));
        let counts = top(items, 10);
        assert_eq!(counts.len(), 10);
        assert_eq!(counts[0], Count { name: "c00".into(), clicks: 100 });
        assert_eq!(counts[1], Count { name: "c14".into(), clicks: 14 });
        assert!(counts.iter().any(|c| c.name == "Unknown" && c.clicks == 7));
    }
}
