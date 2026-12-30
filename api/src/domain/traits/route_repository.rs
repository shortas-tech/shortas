//! Route repository trait.

use std::collections::BTreeMap;

use async_trait::async_trait;
use uuid::Uuid;

use crate::domain::entities::{Result, Route};

/// Route query filters.
#[derive(Debug, Clone, Default)]
pub struct RouteFilters {
    pub status: Option<String>,
    pub workspace_id: Option<Uuid>,
    pub domain_id: Option<Uuid>,
    pub search: Option<String>,
    /// Only these routes.
    pub ids: Option<Vec<Uuid>>,
    /// Order of the listed routes.
    pub sort: RouteSort,
}

/// Order of a route list. Each order ends on the route id, so pages stay
/// stable when creation times or links are equal.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum RouteSort {
    /// Most recently created first.
    #[default]
    CreatedDesc,
    /// Oldest first.
    CreatedAsc,
    /// By link, A to Z.
    LinkAsc,
}

impl RouteSort {
    /// Parses the `sort` query value: `created_desc`, `created_asc` or `link_asc`.
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "created_desc" => Some(Self::CreatedDesc),
            "created_asc" => Some(Self::CreatedAsc),
            "link_asc" => Some(Self::LinkAsc),
            _ => None,
        }
    }

    /// The SQL `ORDER BY` list for this order, over the `routes` table aliased `r`.
    pub fn order_by(self) -> &'static str {
        match self {
            Self::CreatedDesc => "r.created_at DESC, r.id DESC",
            Self::CreatedAsc => "r.created_at ASC, r.id ASC",
            Self::LinkAsc => "lower(r.link) ASC, r.link ASC, r.id ASC",
        }
    }
}

#[cfg(test)]
mod route_sort_tests {
    use super::RouteSort;

    #[test]
    fn parses_known_orders_only() {
        assert_eq!(RouteSort::parse("created_desc"), Some(RouteSort::CreatedDesc));
        assert_eq!(RouteSort::parse("created_asc"), Some(RouteSort::CreatedAsc));
        assert_eq!(RouteSort::parse("link_asc"), Some(RouteSort::LinkAsc));
        assert_eq!(RouteSort::parse("clicks_desc"), None);
        assert_eq!(RouteSort::parse("r.link; DROP TABLE routes"), None);
    }

    #[test]
    fn every_order_ends_on_the_route_id() {
        for sort in [RouteSort::CreatedDesc, RouteSort::CreatedAsc, RouteSort::LinkAsc] {
            assert!(sort.order_by().contains("r.id"), "{sort:?}");
        }
        assert_eq!(RouteSort::default(), RouteSort::CreatedDesc);
    }
}

/// Paginated result.
#[derive(Debug, Clone)]
pub struct PaginatedResult<T> {
    pub items: Vec<T>,
    pub total_count: i64,
    pub page: i32,
    pub page_size: i32,
}

impl<T> PaginatedResult<T> {
    pub fn new(items: Vec<T>, total_count: i64, page: i32, page_size: i32) -> Self {
        Self {
            items,
            total_count,
            page,
            page_size,
        }
    }

    pub fn total_pages(&self) -> i32 {
        ((self.total_count as f64) / (self.page_size as f64)).ceil() as i32
    }
}

/// Lightweight route info for enrichment.
#[derive(Debug, Clone)]
pub struct RouteInfo {
    pub id: Uuid,
    pub link: String,
    pub domain_name: Option<String>,
}

/// Route repository trait for database operations.
#[cfg_attr(any(test, feature = "mocks"), mockall::automock)]
#[async_trait]
pub trait RouteRepository: Send + Sync {
    /// Get route by ID.
    async fn get_by_id(&self, id: Uuid) -> Result<Option<Route>>;

    /// Get route info (link + domain name) for multiple route IDs.
    async fn get_route_info_by_ids(&self, ids: &[Uuid]) -> Result<Vec<RouteInfo>>;

    /// Get route by domain and path.
    async fn get_by_domain_and_path<'a>(
        &self,
        domain: &str,
        path: &str,
        switch: Option<&'a str>,
    ) -> Result<Option<Route>>;

    /// List routes with pagination and filters.
    async fn list(
        &self,
        page: i32,
        page_size: i32,
        filters: RouteFilters,
    ) -> Result<PaginatedResult<Route>>;

    /// Create a new route. Refused with upgrade required when a `main` route
    /// would take its owner (`properties.owner_id`) past `route_limit`
    /// (`None` is unlimited).
    async fn create(&self, route: &Route, route_limit: Option<u64>) -> Result<Route>;

    /// Update an existing route. Not found when it is no longer in the workspace
    /// that `properties.workspace_id` names; [`Self::move_to`] changes that.
    async fn update(&self, route: &Route) -> Result<Route>;

    /// Move a route from one workspace to another, both of the same Owner.
    /// Conversions of the old one that list the route lose it. Not found when
    /// it is not in `from`.
    async fn move_to(&self, id: Uuid, from: Uuid, to: Uuid) -> Result<Route>;

    /// Delete a route by ID.
    async fn delete(&self, id: Uuid) -> Result<()>;

    /// Routes whose conversion coverage the router has not received, by ID.
    async fn pending_coverage(&self, after: Uuid, limit: i64) -> Result<Vec<Uuid>>;

    /// Record the coverage the router received. Returns the coverage it should
    /// have, or `None` if the route is gone.
    async fn mark_coverage_sent(&self, id: Uuid, sent: bool) -> Result<Option<bool>>;

    /// Bulk create routes, all or none. `route_limits` holds each owner's
    /// `routes` limit (`None` is unlimited); an owner missing from it is not
    /// limited.
    async fn bulk_create(&self, routes: &[Route], route_limits: &BTreeMap<String, Option<u64>>) -> Result<Vec<Route>>;

    /// Bulk delete routes by IDs.
    async fn bulk_delete(&self, ids: &[Uuid]) -> Result<()>;

    /// Check if link exists for domain.
    async fn link_exists(&self, domain_id: Uuid, link: &str) -> Result<bool>;

    /// Check which links from a batch already exist for a domain.
    async fn find_existing_links(&self, domain_id: Uuid, links: &[String]) -> Result<Vec<String>>;

    /// Count routes for a domain.
    async fn count_by_domain(&self, domain_id: Uuid) -> Result<i64>;

    /// Get routes by owner ID.
    async fn get_by_owner(&self, owner_id: &str, limit: i32) -> Result<Vec<Route>>;

    /// IDs of the main routes in workspaces `owner_id` is the Owner of.
    /// Ordered by id, the `limit` after `after`.
    async fn owned_route_ids(&self, owner_id: &str, after: Option<Uuid>, limit: i64) -> Result<Vec<Uuid>>;

    /// The `limit` routes after the id `after`, ordered by id.
    async fn list_after(&self, after: Uuid, limit: i64) -> Result<Vec<Route>>;

    /// Count routes for workspace.
    async fn count_by_workspace(&self, workspace_id: Uuid) -> Result<i64>;

    /// Get a small sample of blocked routes for a workspace (for a
    /// dashboard "needs attention" list), ordered most-recently-blocked
    /// first. Use `workspace_stats.blocked_route_count` for the true total.
    async fn list_blocked_by_workspace(&self, workspace_id: Uuid, limit: i32) -> Result<Vec<RouteInfo>>;
}
