//! Route service for orchestrating route operations.

use rand::Rng;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use tracing::{debug, error, warn};
use uuid::Uuid;

use crate::domain::entities::{ApiError, BlockedReason, EntitlementKey, OutboxMessage, Result, Route, RouteDomain, RouteStatus};
use crate::domain::traits::{
    DomainRepository, OutboxRepository, PaginatedResult, RouteFilters, RouteRepository,
    WorkspaceRepository,
};
use crate::infrastructure::http_clients::ClickRouterClient;

use super::EntitlementService;

/// Constants for link generation algorithm
const ALPHABET: &[u8] = b"abcdefghijklmnopqrstuvwxyz0123456789";
const MIN_LENGTH: usize = 3;
const MAX_LENGTH: usize = 10;
const BATCH_SIZE: usize = 10;
const FILL_THRESHOLD: f64 = 0.3; // grow length when >30% of space is used
const MAX_RETRIES: usize = 3;

/// Route service for managing routes.
/// How far [`RouteService::send_pending_coverage`] got.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CoverageProgress {
    /// Nothing is left after the starting point.
    Done,
    /// A full page was sent; continue after this route.
    More(Uuid),
    /// The router kept failing; retry later, after this route.
    Stalled(Uuid),
}

pub struct RouteService {
    route_repo: Arc<dyn RouteRepository>,
    domain_repo: Arc<dyn DomainRepository>,
    outbox_repo: Arc<dyn OutboxRepository>,
    click_router: Arc<ClickRouterClient>,
    workspace_repo: Arc<dyn WorkspaceRepository>,
    entitlements: Arc<EntitlementService>,
}

impl RouteService {
    pub fn new(
        route_repo: Arc<dyn RouteRepository>,
        domain_repo: Arc<dyn DomainRepository>,
        outbox_repo: Arc<dyn OutboxRepository>,
        click_router: Arc<ClickRouterClient>,
        workspace_repo: Arc<dyn WorkspaceRepository>,
        entitlements: Arc<EntitlementService>,
    ) -> Self {
        Self {
            route_repo,
            domain_repo,
            outbox_repo,
            click_router,
            workspace_repo,
            entitlements,
        }
    }

    /// Get route by ID with ownership validation.
    pub async fn get_by_id(&self, id: Uuid, user_id: &str) -> Result<Route> {
        let route = self
            .route_repo
            .get_by_id(id)
            .await?
            .ok_or_else(|| ApiError::not_found("Route", &id.to_string()))?;

        self.validate_read_access(&route, user_id).await?;
        Ok(route)
    }

    /// Get route by domain and path.
    pub async fn get_by_domain_and_path(
        &self,
        domain: &str,
        path: &str,
        user_id: &str,
        switch: Option<&str>,
    ) -> Result<Route> {
        let route = self
            .route_repo
            .get_by_domain_and_path(domain, path, switch)
            .await?
            .ok_or_else(|| ApiError::not_found("Route", &format!("{}/{}", domain, path)))?;

        self.validate_read_access(&route, user_id).await?;
        Ok(route)
    }

    /// List routes with pagination and filters.
    pub async fn list(
        &self,
        user_id: &str,
        page: i32,
        page_size: i32,
        filters: RouteFilters,
    ) -> Result<PaginatedResult<Route>> {
        let mut filters = filters;

        // Don't trust a client-supplied workspace_id filter without checking
        // the caller actually belongs to that workspace.
        if let Some(workspace_id) = &filters.workspace_id {
            let workspace_uuid = Uuid::parse_str(workspace_id)
                .map_err(|_| ApiError::validation("Invalid workspace ID"))?;
            let has_access = self
                .workspace_repo
                .user_has_access(workspace_uuid, user_id)
                .await
                .unwrap_or(false);
            if !has_access {
                return Err(ApiError::forbidden());
            }
            // Inside a shared workspace, routes can belong to any member
            // (e.g. the owner, when an admin created them) - membership
            // above is the access check, not per-route ownership.
        } else if filters.owner_id.is_none() {
            // No workspace context: default to the caller's own routes.
            filters.owner_id = Some(user_id.to_string());
        }

        self.route_repo.list(page, page_size, filters).await
    }

    /// Create a new route.
    pub async fn create(&self, mut route: Route, user_id: &str) -> Result<Route> {
        // Validate domain access
        let domain_id = route
            .domain_id
            .ok_or_else(|| ApiError::required("domain_id"))?;

        let domain = self
            .domain_repo
            .get_by_id(domain_id)
            .await?
            .ok_or_else(|| ApiError::not_found("Domain", &domain_id.to_string()))?;

        // If this route is being created inside a shared workspace, it belongs
        // to the workspace owner's account (so it uses the owner's domains and
        // shows up under their quota/billing) even when an admin member — not
        // the owner — is the one creating it. The admin is still recorded as
        // the creator.
        let effective_owner_id = self.resolve_route_owner(&route, user_id).await?;

        if !domain.can_use(&effective_owner_id) {
            return Err(ApiError::forbidden());
        }

        route.properties.owner_id = Some(effective_owner_id);
        route.properties.creator_id = Some(user_id.to_string());

        // Generate link if not provided
        if route.link.is_empty() {
            route.link = self.suggest_link(domain_id).await?;
        }

        route.normalize_link();
        check_not_reserved(&route)?;
        check_destinations(&route, None)?;
        check_preview(&route)?;

        // Check link uniqueness
        if self.route_repo.link_exists(domain_id, &route.link).await? {
            return Err(ApiError::conflict(format!(
                "Link '{}' already exists in this domain",
                route.link
            )));
        }

        // Set route_id in properties for click-router lookup
        route.properties.route_id = Some(route.id.to_string());

        // Create in database, within the Owner's route limit
        let limit = self.route_limit(&route).await?;
        let created = self.route_repo.create(&route, limit).await?;

        // Propagate to click-router
        self.propagate_route(&created, &domain).await?;

        // Queue for search indexing
        let outbox_msg = OutboxMessage::index_route(created.id);
        let _ = self.outbox_repo.create(&outbox_msg).await;

        if !created.web_destinations().is_empty() {
            self.queue_safety_message(OutboxMessage::check_route_safety(created.id)).await;
        }

        Ok(created)
    }

    /// The route is already saved when this runs, so a failure can only be
    /// reported: the route goes unchecked until it is changed again.
    async fn queue_safety_message(&self, message: OutboxMessage) {
        if let Err(e) = self.outbox_repo.create(&message).await {
            error!(
                message_type = message.message_type.as_str(),
                route_id = %message.payload["route_id"],
                error = %e,
                "Failed to queue a route safety message"
            );
        }
    }

    /// Update an existing route.
    pub async fn update(&self, id: Uuid, updated: Route, user_id: &str) -> Result<Route> {
        let existing = self
            .route_repo
            .get_by_id(id)
            .await?
            .ok_or_else(|| ApiError::not_found("Route", &id.to_string()))?;

        self.validate_write_access(&existing, user_id).await?;

        // Enforce immutable fields
        let mut route = updated;
        route.link = existing.link.clone(); // Link is immutable
        route.domain_id = existing.domain_id; // Domain is immutable
        route.properties.owner_id = existing.properties.owner_id.clone();
        route.properties.creator_id = existing.properties.creator_id.clone();
        route.properties.route_id = existing.properties.route_id.clone();
        // Only safety checks and system admins change a route's status.
        route.status = existing.status.clone();
        self.check_workspace_move(&existing, &mut route, user_id).await?;

        check_destinations(&route, Some(&existing))?;
        check_preview(&route)?;

        let destinations_changed = existing.web_destinations() != route.web_destinations();

        // Update in database
        let saved = self.route_repo.update(&route).await?;

        // Get domain for propagation (non-blocking - log errors but don't fail the request)
        if let Some(domain_id) = saved.domain_id {
            if let Ok(Some(domain)) = self.domain_repo.get_by_id(domain_id).await {
                if let Err(e) = self.propagate_route(&saved, &domain).await {
                    warn!(route_id = %saved.id, error = %e, "Failed to propagate route to click-router");
                }
            }
        }

        // Queue for re-indexing
        let outbox_msg = OutboxMessage::index_route(saved.id);
        let _ = self.outbox_repo.create(&outbox_msg).await;

        // Also when none are left, so the former ones are no longer checked
        if destinations_changed {
            self.queue_safety_message(OutboxMessage::check_route_safety(saved.id)).await;
        }

        Ok(saved)
    }

    /// Apply a status change coming from an external safety check (route-verifier
    /// blocking a route for Safe Browsing, for example). There's no end-user
    /// request behind this, so unlike `update()` it skips ownership validation
    /// and the immutable-field reset, and - crucially - still propagates the
    /// new status to click-router so the redirect-serving store actually
    /// reflects the block instead of only Postgres/the dashboard.
    pub async fn apply_safety_status(&self, route_id: Uuid, status: RouteStatus) -> Result<()> {
        let mut route = self
            .route_repo
            .get_by_id(route_id)
            .await?
            .ok_or_else(|| ApiError::not_found("Route", &route_id.to_string()))?;

        route.status = status;
        let saved = self.route_repo.update(&route).await?;

        if let Some(domain_id) = saved.domain_id {
            if let Ok(Some(domain)) = self.domain_repo.get_by_id(domain_id).await {
                if let Err(e) = self.propagate_route(&saved, &domain).await {
                    warn!(route_id = %saved.id, error = %e, "Failed to propagate safety status to click-router");
                }
            }
        }

        Ok(())
    }

    /// Delete a route.
    pub async fn delete(&self, id: Uuid, user_id: &str) -> Result<()> {
        let route = self
            .route_repo
            .get_by_id(id)
            .await?
            .ok_or_else(|| ApiError::not_found("Route", &id.to_string()))?;

        self.validate_write_access(&route, user_id).await?;

        // Delete from database
        self.route_repo.delete(id).await?;

        // Delete from click-router
        if let Some(domain_id) = route.domain_id {
            if let Ok(Some(domain)) = self.domain_repo.get_by_id(domain_id).await {
                self.delete_from_click_router(&route, &domain.name).await?;
            }
        }

        // Queue for index deletion
        let outbox_msg = OutboxMessage::delete_route_index(id);
        let _ = self.outbox_repo.create(&outbox_msg).await;

        // Queue removal from route-verifier
        self.queue_safety_message(OutboxMessage::delete_route_safety_check(id)).await;

        Ok(())
    }

    /// The `routes` limit of the route's owner (already resolved to the
    /// workspace Owner); `None` is unlimited.
    async fn route_limit(&self, route: &Route) -> Result<Option<u64>> {
        match route.properties.owner_id.as_deref() {
            Some(owner) => self.entitlements.limit(owner, EntitlementKey::Routes).await,
            None => Ok(None),
        }
    }

    /// Bulk create routes.
    pub async fn bulk_create(&self, mut routes: Vec<Route>, user_id: &str) -> Result<Vec<Route>> {
        // Validate all routes and resolve each one's effective owner (see
        // `resolve_route_owner` - same shared-workspace rules as `create`).
        for route in &mut routes {
            route.normalize_link();
            check_not_reserved(route)?;
            check_destinations(route, None)?;
            check_preview(route)?;
            let Some(domain_id) = route.domain_id else {
                return Err(ApiError::required("domain_id"));
            };

            let domain = self
                .domain_repo
                .get_by_id(domain_id)
                .await?
                .ok_or_else(|| ApiError::not_found("Domain", &domain_id.to_string()))?;

            let effective_owner_id = self.resolve_route_owner(route, user_id).await?;

            if !domain.can_use(&effective_owner_id) {
                return Err(ApiError::forbidden());
            }

            route.properties.owner_id = Some(effective_owner_id);
            route.properties.creator_id = Some(user_id.to_string());
        }

        // Create all routes, or none if any Owner would pass their limit
        let mut limits = std::collections::BTreeMap::new();
        for route in &routes {
            if let Some(owner) = route.properties.owner_id.clone() {
                if !limits.contains_key(&owner) {
                    let limit = self.route_limit(route).await?;
                    limits.insert(owner, limit);
                }
            }
        }
        let created = self.route_repo.bulk_create(&routes, &limits).await?;

        // Propagate each to click-router (TODO: batch this)
        for route in &created {
            if let Some(domain_id) = route.domain_id {
                if let Ok(Some(domain)) = self.domain_repo.get_by_id(domain_id).await {
                    let _ = self.propagate_route(route, &domain).await;
                }
            }

            // Queue for indexing
            let outbox_msg = OutboxMessage::index_route(route.id);
            let _ = self.outbox_repo.create(&outbox_msg).await;

            if !route.web_destinations().is_empty() {
                self.queue_safety_message(OutboxMessage::check_route_safety(route.id)).await;
            }
        }

        Ok(created)
    }

    /// Bulk update routes.
    pub async fn bulk_update(&self, mut routes: Vec<Route>, user_id: &str) -> Result<Vec<Route>> {
        // Validate ownership of all routes, as stored and as sent
        for route in &mut routes {
            let existing = self
                .route_repo
                .get_by_id(route.id)
                .await?
                .ok_or_else(|| ApiError::not_found("Route", &route.id.to_string()))?;
            self.validate_write_access(&existing, user_id).await?;
            self.validate_write_access(route, user_id).await?;
            // Only safety checks and system admins change a route's status.
            route.status = existing.status;
            check_destinations(route, None)?;
            check_preview(route)?;
        }

        let updated = self.route_repo.bulk_update(&routes).await?;

        // Propagate and queue for re-indexing
        for route in &updated {
            if let Some(domain_id) = route.domain_id {
                if let Ok(Some(domain)) = self.domain_repo.get_by_id(domain_id).await {
                    let _ = self.propagate_route(route, &domain).await;
                }
            }

            let outbox_msg = OutboxMessage::index_route(route.id);
            let _ = self.outbox_repo.create(&outbox_msg).await;

            self.queue_safety_message(OutboxMessage::check_route_safety(route.id)).await;
        }

        Ok(updated)
    }

    /// Bulk delete routes.
    pub async fn bulk_delete(&self, ids: Vec<Uuid>, user_id: &str) -> Result<()> {
        // Validate ownership of all routes
        for id in &ids {
            let route = self
                .route_repo
                .get_by_id(*id)
                .await?
                .ok_or_else(|| ApiError::not_found("Route", &id.to_string()))?;

            self.validate_write_access(&route, user_id).await?;
        }

        // Get routes for click-router deletion
        let mut routes_to_delete = Vec::new();
        for id in &ids {
            if let Ok(Some(route)) = self.route_repo.get_by_id(*id).await {
                routes_to_delete.push(route);
            }
        }

        // Delete from database
        self.route_repo.bulk_delete(&ids).await?;

        // Delete from click-router
        for route in routes_to_delete {
            if let Some(domain_id) = route.domain_id {
                if let Ok(Some(domain)) = self.domain_repo.get_by_id(domain_id).await {
                    let _ = self.delete_from_click_router(&route, &domain.name).await;
                }
            }

            // Queue for index deletion
            let outbox_msg = OutboxMessage::delete_route_index(route.id);
            let _ = self.outbox_repo.create(&outbox_msg).await;

            // Queue removal from route-verifier
            self.queue_safety_message(OutboxMessage::delete_route_safety_check(route.id)).await;
        }

        Ok(())
    }

    /// Suggest a unique link for a domain.
    ///
    /// Uses a probabilistic algorithm:
    /// 1. Get the route count for the domain (cheap query).
    /// 2. Determine optimal tag length based on fill ratio.
    /// 3. Generate a batch of random candidates.
    /// 4. Check which candidates already exist (single batch query).
    /// 5. Return the first available candidate.
    /// 6. If all collide, retry with increased length.
    pub async fn suggest_link(&self, domain_id: Uuid) -> Result<String> {
        // Validate domain exists
        let domain = self
            .domain_repo
            .get_by_id(domain_id)
            .await?
            .ok_or_else(|| ApiError::not_found("Domain", &domain_id.to_string()))?;

        // Step 1: Get route count for this domain
        let existing_count = self.route_repo.count_by_domain(domain_id).await?;

        // Step 2: Determine optimal length
        let mut length = Self::calculate_optimal_length(existing_count as usize);

        // Steps 3-6: Generate and verify with retries
        for retry in 0..MAX_RETRIES {
            let candidates = Self::generate_candidates(length, BATCH_SIZE);

            // Step 4: Batch-check which candidates already exist
            let existing_links = self
                .route_repo
                .find_existing_links(domain_id, &candidates)
                .await?;
            let existing_set: HashSet<_> = existing_links.into_iter().collect();

            // Step 5: Return first available candidate
            if let Some(available) = candidates.into_iter().find(|c| !existing_set.contains(c)) {
                debug!(
                    tag = %available,
                    domain_id = %domain_id,
                    domain_name = %domain.name,
                    length = length,
                    retry = retry,
                    "Generated slash tag"
                );
                return Ok(available);
            }

            // All candidates collided - increase length and retry
            warn!(
                batch_size = BATCH_SIZE,
                domain_id = %domain_id,
                length = length,
                next_length = length + 1,
                "All candidates collided, retrying with increased length"
            );
            length = (length + 1).min(MAX_LENGTH);
        }

        Err(ApiError::internal(
            "Failed to generate a unique slash tag after maximum retries",
        ))
    }

    /// Calculate optimal tag length based on existing route count.
    /// Find the smallest length L (>= MIN_LENGTH) where fill ratio < threshold.
    fn calculate_optimal_length(existing_count: usize) -> usize {
        let alphabet_size = ALPHABET.len() as f64; // 36

        for length in MIN_LENGTH..=MAX_LENGTH {
            let total_space = alphabet_size.powi(length as i32);
            let fill_ratio = existing_count as f64 / total_space;

            if fill_ratio < FILL_THRESHOLD {
                return length;
            }
        }

        MAX_LENGTH
    }

    /// Generate a batch of random strings from the alphabet.
    fn generate_candidates(length: usize, count: usize) -> Vec<String> {
        let mut rng = rand::rng();
        let alphabet_len = ALPHABET.len();

        (0..count)
            .map(|_| {
                (0..length)
                    .map(|_| {
                        let idx = rng.random_range(0..alphabet_len);
                        ALPHABET[idx] as char
                    })
                    .collect()
            })
            .collect()
    }

    /// Validate user ownership of a route.
    /// Any workspace membership (Owner/Admin/Member) grants read access, in
    /// addition to the literal creator.
    async fn validate_read_access(&self, route: &Route, user_id: &str) -> Result<()> {
        if route.properties.owner_id.as_deref() == Some(user_id) {
            return Ok(());
        }
        if self.has_workspace_membership(route, user_id).await {
            return Ok(());
        }
        Err(ApiError::forbidden())
    }

    /// Only the literal creator or a workspace Owner/Admin may mutate a route.
    /// A plain workspace Member ("User" in the UI) has view-only/stats access.
    /// Also refused while the route's workspace is suspended by plan.
    async fn validate_write_access(&self, route: &Route, user_id: &str) -> Result<()> {
        if route.properties.owner_id.as_deref() != Some(user_id)
            && !self.has_workspace_admin_access(route, user_id).await
        {
            return Err(ApiError::forbidden());
        }
        self.require_writable(route).await
    }

    /// A workspace suspended by its Owner's plan is read-only; its routes
    /// keep redirecting.
    async fn require_writable(&self, route: &Route) -> Result<()> {
        let Some(workspace_id) = route.properties.workspace_id.as_deref().and_then(|w| Uuid::parse_str(w).ok()) else {
            return Ok(());
        };
        match self.workspace_repo.get_by_id(workspace_id).await? {
            Some(workspace) if workspace.suspended_by_plan => {
                Err(self.entitlements.workspace_suspended(workspace_id).await)
            }
            _ => Ok(()),
        }
    }

    async fn has_workspace_membership(&self, route: &Route, user_id: &str) -> bool {
        let Some(workspace_id) = route.properties.workspace_id.as_deref() else {
            return false;
        };
        let Ok(workspace_uuid) = Uuid::parse_str(workspace_id) else {
            return false;
        };
        self.workspace_repo
            .user_has_access(workspace_uuid, user_id)
            .await
            .unwrap_or(false)
    }

    async fn has_workspace_admin_access(&self, route: &Route, user_id: &str) -> bool {
        let Some(workspace_id) = route.properties.workspace_id.as_deref() else {
            return false;
        };
        let Ok(workspace_uuid) = Uuid::parse_str(workspace_id) else {
            return false;
        };
        match self.workspace_repo.get_membership(workspace_uuid, user_id).await {
            Ok(Some(membership)) => membership.is_admin(),
            _ => false,
        }
    }

    /// A route's clicks and conversions count in its workspace, so only an
    /// Owner or Admin there may move one in.
    async fn check_workspace_move(
        &self,
        existing: &Route,
        route: &mut Route,
        user_id: &str,
    ) -> Result<()> {
        let parse = |r: &Route| r.properties.workspace_id.as_deref().map(Uuid::parse_str);
        let current = parse(existing).and_then(|id| id.ok());
        let target = match parse(route) {
            _ if route.properties.workspace_id == existing.properties.workspace_id => return Ok(()),
            None => return Ok(()),
            Some(Ok(target)) => target,
            Some(Err(_)) => return Err(ApiError::validation("Invalid workspace ID")),
        };
        route.properties.workspace_id = Some(target.to_string());
        if current == Some(target) || self.has_workspace_admin_access(route, user_id).await {
            return self.require_writable(route).await;
        }
        Err(ApiError::forbidden())
    }

    /// Determine who a new route should belong to, and that the caller is
    /// actually allowed to create one in the given context.
    ///
    /// - No workspace on the route: the caller owns it, as before.
    /// - Workspace given, caller is its owner: unchanged, caller owns it.
    /// - Workspace given, caller is an admin member (not owner): the route
    ///   belongs to the workspace owner's account instead — `create()` still
    ///   records the caller as `creator_id` separately.
    /// - Workspace given, caller has no admin membership: forbidden. This
    ///   also closes a gap where any caller could previously tag a new route
    ///   with an arbitrary `workspace_id` with no membership check at all.
    async fn resolve_route_owner(&self, route: &Route, user_id: &str) -> Result<String> {
        let Some(workspace_id) = route.properties.workspace_id.as_deref() else {
            return Ok(user_id.to_string());
        };
        let workspace_uuid = Uuid::parse_str(workspace_id)
            .map_err(|_| ApiError::validation("Invalid workspace ID"))?;

        let membership = self
            .workspace_repo
            .get_membership(workspace_uuid, user_id)
            .await?
            .ok_or_else(ApiError::forbidden)?;

        if !membership.is_admin() {
            return Err(ApiError::forbidden());
        }
        self.require_writable(route).await?;
        if membership.is_owner() {
            return Ok(user_id.to_string());
        }

        Ok(self
            .workspace_repo
            .get_owner_user_id(workspace_uuid)
            .await?
            .unwrap_or_else(|| user_id.to_string()))
    }

    /// Propagate route to click-router.
    async fn propagate_route(&self, route: &Route, domain: &RouteDomain) -> Result<()> {
        let domain_name = domain.name.as_str();
        let mut route = route.clone();
        // Coverage can change while the route is being sent. Send it again
        // then, so the router never keeps the older value.
        for _ in 0..3 {
            // Sent whole, rule destinations included: click-router-api
            // builds a conditional route's family (one child route per rule)
            // and replaces the old one. Sending a family built here instead
            // lost every rule's destination, because it rebuilds the family
            // from the main route, whose rules carry none.
            self.click_router
                .upsert_route(domain_name, &served(&route, domain))
                .await
                .map_err(|e| ApiError::external_service(e.to_string()))?;

            let sent = route.properties.track_conversions;
            match self.route_repo.mark_coverage_sent(route.id, sent).await? {
                Some(wanted) if wanted != sent => route.properties.track_conversions = wanted,
                _ => break,
            }
        }

        Ok(())
    }

    /// Re-send one route as it should now be served: after its own plan
    /// suspension changed. A route or domain deleted since is skipped.
    pub async fn sync_route(&self, route_id: Uuid) -> Result<()> {
        let Some(route) = self.route_repo.get_by_id(route_id).await? else {
            return Ok(());
        };
        let Some(domain_id) = route.domain_id else {
            return Ok(());
        };
        let Some(domain) = self.domain_repo.get_by_id(domain_id).await? else {
            return Ok(());
        };
        self.propagate_route(&route, &domain).await
    }

    /// Re-send every route on a domain, as it should now be served: after
    /// the domain's plan suspension changed.
    pub async fn sync_domain_routes(&self, domain_id: Uuid) -> Result<()> {
        const PAGE: i32 = 200;
        let Some(domain) = self.domain_repo.get_by_id(domain_id).await? else {
            return Ok(());
        };
        let mut page = 1;
        loop {
            let filters = RouteFilters { domain_id: Some(domain_id), ..Default::default() };
            let routes = self.route_repo.list(page, PAGE, filters).await?.items;
            let batch: Vec<Route> = routes.iter().flat_map(|r| served(r, &domain).build_family()).collect();
            if !batch.is_empty() {
                self.click_router
                    .bulk_upsert(&domain.name, &batch)
                    .await
                    .map_err(|e| ApiError::external_service(e.to_string()))?;
            }
            if (routes.len() as i32) < PAGE {
                return Ok(());
            }
            page += 1;
        }
    }

    /// Re-send every main route `user_id` owns, as it should now be served:
    /// after a system admin blocked or unblocked them. `served()` reads the
    /// Owner's block from each route, so unblocking leaves a route blocked by
    /// an admin, a safety check or the plan as it was.
    pub async fn sync_owner_routes(&self, user_id: &str) -> Result<()> {
        const PAGE: i64 = 200;
        let mut domains: HashMap<Uuid, Option<RouteDomain>> = HashMap::new();
        let mut after = None;
        loop {
            let ids = self.route_repo.owned_route_ids(user_id, after, PAGE).await?;
            let mut by_domain: HashMap<Uuid, Vec<Route>> = HashMap::new();
            for id in &ids {
                let Some(route) = self.route_repo.get_by_id(*id).await? else { continue };
                let Some(domain_id) = route.domain_id else { continue };
                if !domains.contains_key(&domain_id) {
                    domains.insert(domain_id, self.domain_repo.get_by_id(domain_id).await?);
                }
                if let Some(Some(domain)) = domains.get(&domain_id) {
                    by_domain.entry(domain_id).or_default().extend(served(&route, domain).build_family());
                }
            }
            for (domain_id, batch) in by_domain {
                let Some(Some(domain)) = domains.get(&domain_id) else { continue };
                self.click_router
                    .bulk_upsert(&domain.name, &batch)
                    .await
                    .map_err(|e| ApiError::external_service(e.to_string()))?;
            }
            if (ids.len() as i64) < PAGE {
                return Ok(());
            }
            after = ids.last().copied();
        }
    }

    /// Send changed conversion coverage to the router, one page of routes
    /// after `after`. What was sent is recorded per route, so an interrupted
    /// run continues where it stopped.
    pub async fn send_pending_coverage(&self, after: Uuid) -> Result<CoverageProgress> {
        const PAGE: i64 = 200;
        const MAX_FAILURES: u32 = 5;

        let ids = self.route_repo.pending_coverage(after, PAGE).await?;
        let mut failures = 0;
        for id in &ids {
            match self.send_coverage(*id).await {
                Ok(()) => failures = 0,
                Err(e) => {
                    warn!(route_id = %id, error = %e, "Failed to send conversion coverage");
                    failures += 1;
                    // Probably an outage. Continue after this route next time,
                    // so a few bad routes can't hold up the rest.
                    if failures == MAX_FAILURES {
                        return Ok(CoverageProgress::Stalled(*id));
                    }
                }
            }
        }
        Ok(match ids.last() {
            Some(last) if ids.len() as i64 == PAGE => CoverageProgress::More(*last),
            _ => CoverageProgress::Done,
        })
    }

    async fn send_coverage(&self, id: Uuid) -> Result<()> {
        let Some(mut route) = self.route_repo.get_by_id(id).await? else {
            return Ok(());
        };
        let domain = match route.domain_id {
            Some(domain_id) => self.domain_repo.get_by_id(domain_id).await?,
            None => None,
        };
        let Some(domain) = domain else {
            // Unreachable without a domain, so there is nothing to send.
            self.route_repo
                .mark_coverage_sent(id, route.properties.track_conversions)
                .await?;
            return Ok(());
        };

        // The route may be edited or deleted meanwhile; don't leave the
        // router with what was read here.
        for _ in 0..3 {
            self.propagate_route(&route, &domain).await?;
            match self.route_repo.get_by_id(id).await? {
                Some(current) if current == route => break,
                Some(current) => route = current,
                None => return self.delete_from_click_router(&route, &domain.name).await,
            }
        }
        Ok(())
    }

    /// Delete route from click-router.
    async fn delete_from_click_router(&self, route: &Route, domain_name: &str) -> Result<()> {
        // Delete route family for conditional routes
        let family = route.clone().build_family();

        for r in family {
            self.click_router
                .delete_route(domain_name, &r.link, &r.switch)
                .await
                .map_err(|e| ApiError::external_service(e.to_string()))?;
        }

        Ok(())
    }
}

/// Destinations need a scheme. Browsers follow `//host/path` to another site,
/// but without a scheme it isn't recognized as a web address and would skip the
/// safety check. Destinations the route already had are accepted, so that older
/// routes can still be changed.
fn check_destinations(route: &Route, existing: Option<&Route>) -> Result<()> {
    let is_new = |dest: &str| !existing.is_some_and(|e| e.destinations().any(|d| d == dest));
    let invalid = route
        .destinations()
        .find(|dest| !dest.is_empty() && url::Url::parse(dest).is_err() && is_new(dest));
    match invalid {
        Some(dest) => Err(ApiError::validation(format!(
            "Invalid destination '{dest}': use a full address such as https://example.com"
        ))),
        None => Ok(()),
    }
}

const PREVIEW_TITLE_MAX: usize = 200;
const PREVIEW_DESCRIPTION_MAX: usize = 500;
const PREVIEW_IMAGE_URL_MAX: usize = 2048;

/// What link-preview crawlers are shown. A title is needed while OpenGraph is
/// on; the limits apply whenever a value is set, so values kept while it is
/// off are still valid when it is turned back on.
fn check_preview(route: &Route) -> Result<()> {
    let props = &route.properties;
    let title = props.og_title.as_deref().map(str::trim).unwrap_or("");
    if props.opengraph && title.is_empty() {
        return Err(ApiError::validation("Preview title is required while OpenGraph is on"));
    }
    if title.chars().count() > PREVIEW_TITLE_MAX {
        return Err(ApiError::validation(format!(
            "Preview title must be at most {PREVIEW_TITLE_MAX} characters"
        )));
    }
    if let Some(description) = &props.og_description {
        if description.chars().count() > PREVIEW_DESCRIPTION_MAX {
            return Err(ApiError::validation(format!(
                "Preview description must be at most {PREVIEW_DESCRIPTION_MAX} characters"
            )));
        }
    }
    if let Some(image) = props.og_image_url.as_deref().filter(|i| !i.trim().is_empty()) {
        let is_https = url::Url::parse(image).is_ok_and(|u| u.scheme() == "https" && u.host().is_some());
        if !is_https || image.len() > PREVIEW_IMAGE_URL_MAX {
            return Err(ApiError::validation(format!(
                "Preview image URL must be a full https address of at most {PREVIEW_IMAGE_URL_MAX} characters"
            )));
        }
    }
    Ok(())
}

fn check_not_reserved(route: &Route) -> Result<()> {
    if route.link_is_reserved() {
        return Err(ApiError::validation(
            "Links under '.well-known/shortas/' are reserved",
        ));
    }
    Ok(())
}

/// The route as the router should serve it. In order:
///
/// 1. blocked by a system admin, or its workspace Owner is blocked: `admin`;
/// 2. it or its domain is suspended by plan: `plan`;
/// 3. otherwise its stored status (active, or blocked by a safety check).
///
/// The stored status is left alone, so a passing safety check or a plan
/// restore cannot lift an admin's block, and lifting either overlay brings
/// back any safety block.
pub(crate) fn served(route: &Route, domain: &RouteDomain) -> Route {
    let mut route = route.clone();
    if route.admin_blocked || route.owner_blocked {
        route.status = RouteStatus::Blocked(BlockedReason::Reasoned(ADMIN_BLOCK_REASON.to_string()));
    } else if domain.suspended_by_plan || route.suspended_by_plan {
        route.status = RouteStatus::Blocked(BlockedReason::Reasoned(PLAN_BLOCK_REASON.to_string()));
    }
    route
}

/// Shown by the router's blocked page for routes on a suspended domain.
pub const PLAN_BLOCK_REASON: &str = "plan";

/// Shown by the router's blocked page for routes a system admin disabled,
/// directly or by blocking their Owner. The admin's own reason is never sent.
pub const ADMIN_BLOCK_REASON: &str = "admin";

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::entities::{
        DestinationFormat, RouteDomain, RouteProperties, RouteStatus, RoutingPolicy,
        RoutingTerminal, UserWorkspace,
    };
    use crate::domain::traits::{MockDomainRepository, MockOutboxRepository, MockRouteRepository, MockWorkspaceRepository};
    use crate::settings::ClickRouterSettings;
    use wiremock::matchers::method;
    use wiremock::{Mock, MockServer, ResponseTemplate};

    /// A click-router double that accepts any PUT/DELETE, for tests that
    /// need propagation to succeed but aren't asserting on it directly.
    async fn ok_click_router() -> Arc<ClickRouterClient> {
        let server = MockServer::start().await;
        Mock::given(method("PUT")).respond_with(ResponseTemplate::new(200)).mount(&server).await;
        Mock::given(method("DELETE")).respond_with(ResponseTemplate::new(200)).mount(&server).await;
        // Leak the server so it outlives the client for the duration of the test process;
        // acceptable in a test-only helper used once per test.
        let uri = server.uri();
        std::mem::forget(server);
        Arc::new(ClickRouterClient::new(&ClickRouterSettings { base_url: uri, timeout_ms: 5000 }).unwrap())
    }

    fn sample_domain(owner_id: &str) -> RouteDomain {
        RouteDomain::new("example.com".to_string(), owner_id.to_string())
    }

    fn route_with_domain(domain_id: Uuid, link: &str) -> Route {
        Route {
            id: Uuid::new_v4(),
            switch: "main".to_string(),
            link: link.to_string(),
            dest: Some("https://example.com".to_string()),
            dest_format: DestinationFormat::Http,
            code: None,
            ttl: None,
            status: RouteStatus::Active,
            terminal: RoutingTerminal::External,
            policy: RoutingPolicy::Basic,
            properties: RouteProperties::default(),
            domain_id: Some(domain_id),
            ..Default::default()
        }
    }

    async fn service(
        mut route_repo: MockRouteRepository,
        domain_repo: MockDomainRepository,
        outbox_repo: MockOutboxRepository,
        workspace_repo: MockWorkspaceRepository,
    ) -> RouteService {
        route_repo
            .expect_mark_coverage_sent()
            .returning(|_, sent| Ok(Some(sent)));
        RouteService::new(
            Arc::new(route_repo),
            Arc::new(domain_repo),
            Arc::new(outbox_repo),
            ok_click_router().await,
            Arc::new(workspace_repo),
            crate::application::services::entitlement_service::tests::no_entitlements(),
        )
    }

    // --- pure helpers ---

    #[test]
    fn test_calculate_optimal_length_grows_with_existing_count() {
        assert_eq!(RouteService::calculate_optimal_length(0), MIN_LENGTH);
        // 36^3 = 46656; 30% of that is ~13996, so above that it should grow to length 4.
        assert_eq!(RouteService::calculate_optimal_length(20_000), 4);
    }

    #[test]
    fn test_generate_candidates_respects_length_count_and_alphabet() {
        let candidates = RouteService::generate_candidates(5, 10);
        assert_eq!(candidates.len(), 10);
        for c in &candidates {
            assert_eq!(c.len(), 5);
            assert!(c.bytes().all(|b| ALPHABET.contains(&b)));
        }
    }

    // --- suggest_link ---

    #[tokio::test]
    async fn test_suggest_link_returns_available_candidate() {
        let domain_id = Uuid::new_v4();
        let mut domain_repo = MockDomainRepository::new();
        domain_repo
            .expect_get_by_id()
            .returning(move |_| Ok(Some(sample_domain("owner-1"))));

        let mut route_repo = MockRouteRepository::new();
        route_repo.expect_count_by_domain().returning(|_| Ok(0));
        route_repo.expect_find_existing_links().returning(|_, _| Ok(vec![]));

        let svc = service(
            route_repo,
            domain_repo,
            MockOutboxRepository::new(),
            MockWorkspaceRepository::new(),
        )
        .await;

        let link = svc.suggest_link(domain_id).await.unwrap();
        assert_eq!(link.len(), MIN_LENGTH);
        assert!(link.bytes().all(|b| ALPHABET.contains(&b)));
    }

    #[tokio::test]
    async fn test_suggest_link_domain_not_found() {
        let domain_id = Uuid::new_v4();
        let mut domain_repo = MockDomainRepository::new();
        domain_repo.expect_get_by_id().returning(|_| Ok(None));

        let svc = service(
            MockRouteRepository::new(),
            domain_repo,
            MockOutboxRepository::new(),
            MockWorkspaceRepository::new(),
        )
        .await;

        let err = svc.suggest_link(domain_id).await.unwrap_err();
        assert_eq!(err.code, crate::domain::entities::ErrorCode::NotFound);
    }

    #[tokio::test]
    async fn test_suggest_link_exhausts_retries_when_all_candidates_collide() {
        let domain_id = Uuid::new_v4();
        let mut domain_repo = MockDomainRepository::new();
        domain_repo
            .expect_get_by_id()
            .returning(move |_| Ok(Some(sample_domain("owner-1"))));

        let mut route_repo = MockRouteRepository::new();
        route_repo.expect_count_by_domain().returning(|_| Ok(0));
        // Echo every candidate back as "already existing" to force exhaustion.
        route_repo
            .expect_find_existing_links()
            .returning(|_, links| Ok(links.to_vec()));

        let svc = service(
            route_repo,
            domain_repo,
            MockOutboxRepository::new(),
            MockWorkspaceRepository::new(),
        )
        .await;

        let err = svc.suggest_link(domain_id).await.unwrap_err();
        assert_eq!(err.code, crate::domain::entities::ErrorCode::InternalError);
    }

    // --- get_by_id access control ---

    #[tokio::test]
    async fn test_get_by_id_allows_owner() {
        let domain_id = Uuid::new_v4();
        let mut route = route_with_domain(domain_id, "abc");
        route.properties.owner_id = Some("owner-1".to_string());
        let route_id = route.id;

        let mut route_repo = MockRouteRepository::new();
        route_repo.expect_get_by_id().returning(move |_| Ok(Some(route.clone())));

        let svc = service(
            route_repo,
            MockDomainRepository::new(),
            MockOutboxRepository::new(),
            MockWorkspaceRepository::new(),
        )
        .await;

        let result = svc.get_by_id(route_id, "owner-1").await.unwrap();
        assert_eq!(result.id, route_id);
    }

    #[tokio::test]
    async fn test_get_by_id_allows_workspace_member() {
        let domain_id = Uuid::new_v4();
        let workspace_id = Uuid::new_v4();
        let mut route = route_with_domain(domain_id, "abc");
        route.properties.owner_id = Some("owner-1".to_string());
        route.properties.workspace_id = Some(workspace_id.to_string());
        let route_id = route.id;

        let mut route_repo = MockRouteRepository::new();
        route_repo.expect_get_by_id().returning(move |_| Ok(Some(route.clone())));

        let mut workspace_repo = MockWorkspaceRepository::new();
        workspace_repo.expect_user_has_access().returning(|_, _| Ok(true));

        let svc = service(route_repo, MockDomainRepository::new(), MockOutboxRepository::new(), workspace_repo).await;

        let result = svc.get_by_id(route_id, "member-1").await.unwrap();
        assert_eq!(result.id, route_id);
    }

    #[tokio::test]
    async fn test_get_by_id_denies_non_member() {
        let domain_id = Uuid::new_v4();
        let mut route = route_with_domain(domain_id, "abc");
        route.properties.owner_id = Some("owner-1".to_string());
        let route_id = route.id;

        let mut route_repo = MockRouteRepository::new();
        route_repo.expect_get_by_id().returning(move |_| Ok(Some(route.clone())));

        let svc = service(
            route_repo,
            MockDomainRepository::new(),
            MockOutboxRepository::new(),
            MockWorkspaceRepository::new(),
        )
        .await;

        let err = svc.get_by_id(route_id, "stranger").await.unwrap_err();
        assert_eq!(err.code, crate::domain::entities::ErrorCode::Forbidden);
    }

    #[tokio::test]
    async fn test_get_by_id_not_found() {
        let mut route_repo = MockRouteRepository::new();
        route_repo.expect_get_by_id().returning(|_| Ok(None));

        let svc = service(
            route_repo,
            MockDomainRepository::new(),
            MockOutboxRepository::new(),
            MockWorkspaceRepository::new(),
        )
        .await;

        let err = svc.get_by_id(Uuid::new_v4(), "owner-1").await.unwrap_err();
        assert_eq!(err.code, crate::domain::entities::ErrorCode::NotFound);
    }

    // --- create ---

    #[tokio::test]
    async fn test_create_requires_domain_id() {
        let mut route = route_with_domain(Uuid::new_v4(), "abc");
        route.domain_id = None;

        let svc = service(
            MockRouteRepository::new(),
            MockDomainRepository::new(),
            MockOutboxRepository::new(),
            MockWorkspaceRepository::new(),
        )
        .await;

        let err = svc.create(route, "owner-1").await.unwrap_err();
        assert_eq!(err.code, crate::domain::entities::ErrorCode::ValidationError);
    }

    #[tokio::test]
    async fn test_create_domain_not_found() {
        let domain_id = Uuid::new_v4();
        let route = route_with_domain(domain_id, "abc");

        let mut domain_repo = MockDomainRepository::new();
        domain_repo.expect_get_by_id().returning(|_| Ok(None));

        let svc = service(
            MockRouteRepository::new(),
            domain_repo,
            MockOutboxRepository::new(),
            MockWorkspaceRepository::new(),
        )
        .await;

        let err = svc.create(route, "owner-1").await.unwrap_err();
        assert_eq!(err.code, crate::domain::entities::ErrorCode::NotFound);
    }

    #[tokio::test]
    async fn test_create_forbidden_when_domain_not_usable_by_owner() {
        let domain_id = Uuid::new_v4();
        let route = route_with_domain(domain_id, "abc");

        let mut domain_repo = MockDomainRepository::new();
        // Domain owned by someone else and not shared.
        domain_repo
            .expect_get_by_id()
            .returning(move |_| Ok(Some(sample_domain("someone-else"))));

        let svc = service(
            MockRouteRepository::new(),
            domain_repo,
            MockOutboxRepository::new(),
            MockWorkspaceRepository::new(),
        )
        .await;

        let err = svc.create(route, "owner-1").await.unwrap_err();
        assert_eq!(err.code, crate::domain::entities::ErrorCode::Forbidden);
    }

    #[tokio::test]
    async fn test_create_conflict_when_link_exists() {
        let domain_id = Uuid::new_v4();
        let route = route_with_domain(domain_id, "abc");

        let mut domain_repo = MockDomainRepository::new();
        domain_repo
            .expect_get_by_id()
            .returning(move |_| Ok(Some(sample_domain("owner-1"))));

        let mut route_repo = MockRouteRepository::new();
        route_repo.expect_link_exists().returning(|_, _| Ok(true));

        let svc = service(
            route_repo,
            domain_repo,
            MockOutboxRepository::new(),
            MockWorkspaceRepository::new(),
        )
        .await;

        let err = svc.create(route, "owner-1").await.unwrap_err();
        assert_eq!(err.code, crate::domain::entities::ErrorCode::Conflict);
    }

    #[tokio::test]
    async fn test_create_happy_path_sets_owner_creator_and_queues_outbox() {
        let domain_id = Uuid::new_v4();
        let route = route_with_domain(domain_id, "abc");

        let mut domain_repo = MockDomainRepository::new();
        domain_repo
            .expect_get_by_id()
            .returning(move |_| Ok(Some(sample_domain("owner-1"))));

        let mut route_repo = MockRouteRepository::new();
        route_repo.expect_link_exists().returning(|_, _| Ok(false));
        route_repo.expect_create().returning(|r, _| Ok(r.clone()));

        let mut outbox_repo = MockOutboxRepository::new();
        // index_route + check_route_safety (has a web destination)
        outbox_repo.expect_create().times(2).returning(|m| Ok(m.clone()));

        let svc = service(route_repo, domain_repo, outbox_repo, MockWorkspaceRepository::new()).await;

        let created = svc.create(route, "owner-1").await.unwrap();
        assert_eq!(created.properties.owner_id, Some("owner-1".to_string()));
        assert_eq!(created.properties.creator_id, Some("owner-1".to_string()));
        assert_eq!(created.properties.route_id, Some(created.id.to_string()));
    }

    #[tokio::test]
    async fn create_passes_the_owners_route_limit_and_returns_its_refusal() {
        use crate::domain::entities::{EntitlementValue, ErrorCode, Plan};
        use crate::domain::traits::{MockPlanRepository, UserPlan};

        let route = route_with_domain(Uuid::new_v4(), "abc");
        let mut domain_repo = MockDomainRepository::new();
        domain_repo.expect_get_by_id().returning(|_| Ok(Some(sample_domain("owner-1"))));
        let mut route_repo = MockRouteRepository::new();
        route_repo.expect_link_exists().returning(|_, _| Ok(false));
        route_repo
            .expect_create()
            .withf(|r, limit| r.properties.owner_id.as_deref() == Some("owner-1") && *limit == Some(3))
            .returning(|_, _| Err(ApiError::upgrade_required("routes", serde_json::json!(3), Some(3))));
        route_repo.expect_mark_coverage_sent().returning(|_, sent| Ok(Some(sent)));

        let mut plans = MockPlanRepository::new();
        plans.expect_user_plan().withf(|u| u == "owner-1").returning(|_| {
            Ok(Some(UserPlan {
                plan: Plan {
                    id: Uuid::nil(),
                    key: "free".into(),
                    name: "Free".into(),
                    price: None,
                    is_default: true,
                    entitlements: [(EntitlementKey::Routes, EntitlementValue::Limit(Some(3)))].into(),
                    created_at: chrono::Utc::now(),
                    updated_at: chrono::Utc::now(),
                },
                grants: vec![],
            }))
        });
        let svc = RouteService::new(
            Arc::new(route_repo),
            Arc::new(domain_repo),
            Arc::new(MockOutboxRepository::new()),
            ok_click_router().await,
            Arc::new(MockWorkspaceRepository::new()),
            Arc::new(EntitlementService::new(Arc::new(plans), Arc::new(MockWorkspaceRepository::new()))),
        );

        let err = svc.create(route, "owner-1").await.unwrap_err();
        assert_eq!(err.code, ErrorCode::UpgradeRequired);
        assert_eq!(err.entitlement.unwrap().key, "routes");
    }

    #[tokio::test]
    async fn test_create_in_shared_workspace_assigns_owner_to_workspace_owner() {
        let domain_id = Uuid::new_v4();
        let workspace_id = Uuid::new_v4();
        let mut route = route_with_domain(domain_id, "abc");
        route.properties.workspace_id = Some(workspace_id.to_string());

        let mut domain_repo = MockDomainRepository::new();
        // Domain belongs to the workspace owner, not the admin creating it.
        domain_repo
            .expect_get_by_id()
            .returning(move |_| Ok(Some(sample_domain("workspace-owner"))));

        let mut route_repo = MockRouteRepository::new();
        route_repo.expect_link_exists().returning(|_, _| Ok(false));
        route_repo.expect_create().returning(|r, _| Ok(r.clone()));

        let mut outbox_repo = MockOutboxRepository::new();
        outbox_repo.expect_create().times(2).returning(|m| Ok(m.clone()));

        let mut workspace_repo = MockWorkspaceRepository::new();
        workspace_repo.expect_get_by_id().returning(|id| Ok(Some(crate::domain::entities::Workspace { id, ..Default::default() })));
        let admin_membership = UserWorkspace::new("admin-1".to_string(), workspace_id, "Admin".to_string());
        workspace_repo
            .expect_get_membership()
            .returning(move |_, _| Ok(Some(admin_membership.clone())));
        workspace_repo
            .expect_get_owner_user_id()
            .returning(|_| Ok(Some("workspace-owner".to_string())));

        let svc = service(route_repo, domain_repo, outbox_repo, workspace_repo).await;

        let created = svc.create(route, "admin-1").await.unwrap();
        assert_eq!(created.properties.owner_id, Some("workspace-owner".to_string()));
        assert_eq!(created.properties.creator_id, Some("admin-1".to_string()));
    }

    #[tokio::test]
    async fn test_create_forbidden_when_no_workspace_membership() {
        let domain_id = Uuid::new_v4();
        let workspace_id = Uuid::new_v4();
        let mut route = route_with_domain(domain_id, "abc");
        route.properties.workspace_id = Some(workspace_id.to_string());

        let mut domain_repo = MockDomainRepository::new();
        domain_repo
            .expect_get_by_id()
            .returning(move |_| Ok(Some(sample_domain("owner-1"))));

        let mut workspace_repo = MockWorkspaceRepository::new();
        workspace_repo.expect_get_membership().returning(|_, _| Ok(None));

        let svc = service(
            MockRouteRepository::new(),
            domain_repo,
            MockOutboxRepository::new(),
            workspace_repo,
        )
        .await;

        let err = svc.create(route, "stranger").await.unwrap_err();
        assert_eq!(err.code, crate::domain::entities::ErrorCode::Forbidden);
    }

    // --- update ---

    #[tokio::test]
    async fn test_update_preserves_immutable_fields() {
        let domain_id = Uuid::new_v4();
        let other_domain_id = Uuid::new_v4();
        let mut existing = route_with_domain(domain_id, "original-link");
        existing.properties.owner_id = Some("owner-1".to_string());
        existing.properties.creator_id = Some("owner-1".to_string());
        existing.properties.route_id = Some(existing.id.to_string());
        let route_id = existing.id;

        let mut attempted_update = existing.clone();
        attempted_update.link = "hacked-link".to_string();
        attempted_update.domain_id = Some(other_domain_id);
        attempted_update.properties.owner_id = Some("attacker".to_string());
        attempted_update.dest = Some("https://still-example.com".to_string());

        let mut route_repo = MockRouteRepository::new();
        route_repo.expect_get_by_id().returning(move |_| Ok(Some(existing.clone())));
        route_repo.expect_update().returning(|r| Ok(r.clone()));

        let mut domain_repo = MockDomainRepository::new();
        domain_repo
            .expect_get_by_id()
            .returning(move |_| Ok(Some(sample_domain("owner-1"))));

        let mut outbox_repo = MockOutboxRepository::new();
        outbox_repo.expect_create().returning(|m| Ok(m.clone()));

        let svc = service(route_repo, domain_repo, outbox_repo, MockWorkspaceRepository::new()).await;

        let saved = svc.update(route_id, attempted_update, "owner-1").await.unwrap();
        assert_eq!(saved.link, "original-link");
        assert_eq!(saved.domain_id, Some(domain_id));
        assert_eq!(saved.properties.owner_id, Some("owner-1".to_string()));
    }

    /// Only safety checks and system admins change a route's status: an edit
    /// or bulk edit that sends another status keeps the stored one.
    #[tokio::test]
    async fn owners_cannot_unblock_by_editing() {
        let mut blocked = route_with_domain(Uuid::new_v4(), "spam");
        blocked.properties.owner_id = Some("owner-1".to_string());
        blocked.status = RouteStatus::Blocked(BlockedReason::Reasoned("MALWARE".into()));
        let mut route_repo = MockRouteRepository::new();
        let stored = blocked.clone();
        route_repo.expect_get_by_id().returning(move |_| Ok(Some(stored.clone())));
        route_repo.expect_update().returning(|r| Ok(r.clone()));
        route_repo.expect_bulk_update().returning(|r| Ok(r.to_vec()));
        let (svc, _) = recording_service(route_repo).await;

        let attempt = Route { status: RouteStatus::Active, ..blocked.clone() };
        let saved = svc.update(blocked.id, attempt.clone(), "owner-1").await.unwrap();
        assert_eq!(saved.status, blocked.status);
        let saved = svc.bulk_update(vec![attempt], "owner-1").await.unwrap();
        assert_eq!(saved[0].status, blocked.status);

        // Nor block one: a block is a safety check's or an admin's to set.
        let mut active = blocked.clone();
        active.status = RouteStatus::Active;
        let mut route_repo = MockRouteRepository::new();
        route_repo.expect_get_by_id().returning(move |_| Ok(Some(active.clone())));
        route_repo.expect_update().returning(|r| Ok(r.clone()));
        let (svc, _) = recording_service(route_repo).await;
        let saved = svc.update(blocked.id, blocked.clone(), "owner-1").await.unwrap();
        assert!(saved.status.is_active());
    }

    fn with_condition(mut route: Route, rule: serde_json::Value, dest: Option<&str>) -> Route {
        route.policy = serde_json::from_value(serde_json::json!({
            "type": "Conditional",
            "conditions": [{ "key": "c", "condition": rule, "dest": dest }],
        }))
        .unwrap();
        route
    }

    /// An outbox that records the type of every message, and a service using it.
    async fn recording_service(
        route_repo: MockRouteRepository,
    ) -> (RouteService, Arc<std::sync::Mutex<Vec<&'static str>>>) {
        let queued = Arc::new(std::sync::Mutex::new(vec![]));
        let log = queued.clone();
        let mut outbox_repo = MockOutboxRepository::new();
        outbox_repo.expect_create().returning(move |m| {
            log.lock().unwrap().push(m.message_type.as_str());
            Ok(m.clone())
        });
        let mut domain_repo = MockDomainRepository::new();
        domain_repo.expect_get_by_id().returning(|_| Ok(Some(sample_domain("owner-1"))));
        (service(route_repo, domain_repo, outbox_repo, MockWorkspaceRepository::new()).await, queued)
    }

    async fn update_queues_check(existing: Route, updated: Route) -> bool {
        let id = existing.id;
        let mut route_repo = MockRouteRepository::new();
        route_repo.expect_get_by_id().returning(move |_| Ok(Some(existing.clone())));
        route_repo.expect_update().returning(|r| Ok(r.clone()));
        let (svc, queued) = recording_service(route_repo).await;
        svc.update(id, updated, "owner-1").await.unwrap();
        let queued = queued.lock().unwrap();
        queued.contains(&"CheckRouteSafety")
    }

    #[test]
    fn destinations_need_a_scheme() {
        let to = |dest: &str| Route { dest: Some(dest.to_string()), ..route_with_domain(Uuid::nil(), "abc") };

        for dest in ["https://example.com/a?b=c#d", "HTTP://example.com", "myapp://open", "mailto:a@example.com", ""] {
            assert!(check_destinations(&to(dest), None).is_ok(), "{dest:?}");
        }
        for dest in ["//example.com/x", "/\\example.com", "\\\\example.com", " //example.com", "\t//example.com", "example.com", "/path", "https://"] {
            let err = check_destinations(&to(dest), None).unwrap_err();
            assert_eq!(err.code, crate::domain::entities::ErrorCode::ValidationError, "{dest:?}");
        }

        let in_condition = with_condition(to("https://example.com"), serde_json::json!({}), Some("//evil.example"));
        assert!(check_destinations(&in_condition, None).is_err());

        // An older route keeps its destination, but can't get another bad one.
        let old = to("//old.example");
        assert!(check_destinations(&old, Some(&old)).is_ok());
        assert!(check_destinations(&to("//new.example"), Some(&old)).is_err());
    }

    fn with_preview(on: bool, title: Option<&str>, description: Option<&str>, image: Option<&str>) -> Route {
        let mut route = route_with_domain(Uuid::nil(), "abc");
        route.properties.opengraph = on;
        route.properties.og_title = title.map(str::to_string);
        route.properties.og_description = description.map(str::to_string);
        route.properties.og_image_url = image.map(str::to_string);
        route
    }

    fn preview_error(route: &Route) -> String {
        let err = check_preview(route).unwrap_err();
        assert_eq!(err.code, crate::domain::entities::ErrorCode::ValidationError);
        err.message
    }

    #[test]
    fn preview_title_is_required_while_opengraph_is_on() {
        assert!(preview_error(&with_preview(true, None, None, None)).contains("Preview title"));
        assert!(preview_error(&with_preview(true, Some("   "), None, None)).contains("Preview title"));
        // Off, nothing is needed.
        assert!(check_preview(&with_preview(false, None, None, None)).is_ok());
        // Description and image are optional.
        assert!(check_preview(&with_preview(true, Some("Spring sale"), None, None)).is_ok());
    }

    #[test]
    fn preview_fields_have_limits() {
        let ok_title = "t".repeat(200);
        assert!(check_preview(&with_preview(true, Some(&ok_title), None, None)).is_ok());
        let long_title = "t".repeat(201);
        assert!(preview_error(&with_preview(true, Some(&long_title), None, None)).contains("Preview title"));
        // Characters, not bytes.
        let accented = "é".repeat(200);
        assert!(check_preview(&with_preview(true, Some(&accented), None, None)).is_ok());

        let ok_description = "d".repeat(500);
        assert!(check_preview(&with_preview(true, Some("t"), Some(&ok_description), None)).is_ok());
        let long_description = "d".repeat(501);
        assert!(preview_error(&with_preview(true, Some("t"), Some(&long_description), None)).contains("Preview description"));

        // Limits apply while OpenGraph is off too.
        assert!(preview_error(&with_preview(false, Some(&long_title), None, None)).contains("Preview title"));
    }

    #[test]
    fn preview_image_must_be_an_https_address() {
        assert!(check_preview(&with_preview(true, Some("t"), None, Some("https://cdn.example.com/card.png"))).is_ok());
        for image in ["http://example.com/card.png", "//example.com/card.png", "card.png", "javascript:alert(1)", "data:image/png;base64,AAAA", "https://"] {
            assert!(preview_error(&with_preview(true, Some("t"), None, Some(image))).contains("Preview image URL"), "{image:?}");
        }
        let long = format!("https://cdn.example.com/{}", "a".repeat(2048));
        assert!(preview_error(&with_preview(true, Some("t"), None, Some(&long))).contains("Preview image URL"));
    }

    #[tokio::test]
    async fn update_is_refused_when_opengraph_is_on_without_a_title() {
        let mut existing = route_with_domain(Uuid::nil(), "abc");
        existing.properties.owner_id = Some("owner-1".to_string());
        let id = existing.id;
        let mut route_repo = MockRouteRepository::new();
        route_repo.expect_get_by_id().returning(move |_| Ok(Some(existing.clone())));
        route_repo.expect_update().never();
        let (svc, _) = recording_service(route_repo).await;

        let mut updated = with_preview(true, None, Some("No title"), None);
        updated.id = id;
        let err = svc.update(id, updated, "owner-1").await.unwrap_err();
        assert_eq!(err.code, crate::domain::entities::ErrorCode::ValidationError);
        assert!(err.message.contains("Preview title"));
    }

    /// The repositories fail the test if anything is written.
    #[tokio::test]
    async fn routes_with_a_destination_without_a_scheme_are_not_saved() {
        let mut good = route_with_domain(Uuid::new_v4(), "abc");
        good.properties.owner_id = Some("owner-1".to_string());
        let bad = Route { dest: Some("//evil.example".to_string()), ..good.clone() };

        let mut route_repo = MockRouteRepository::new();
        route_repo.expect_get_by_id().returning(move |_| Ok(Some(good.clone())));
        let (svc, queued) = recording_service(route_repo).await;

        let errors = [
            svc.create(bad.clone(), "owner-1").await.unwrap_err(),
            svc.update(bad.id, bad.clone(), "owner-1").await.unwrap_err(),
            svc.bulk_create(vec![bad.clone()], "owner-1").await.unwrap_err(),
            svc.bulk_update(vec![bad], "owner-1").await.unwrap_err(),
        ];
        for err in errors {
            assert!(err.message.contains("//evil.example"), "{}", err.message);
        }
        assert!(queued.lock().unwrap().is_empty());
    }

    #[tokio::test]
    async fn update_queues_a_safety_check_when_any_destination_changes() {
        let mut basic = route_with_domain(Uuid::new_v4(), "abc");
        basic.properties.owner_id = Some("owner-1".to_string());
        let ios = serde_json::json!({ "os": { "EQ": "ios" } });
        let android = serde_json::json!({ "os": { "EQ": "android" } });
        let existing = with_condition(basic.clone(), ios.clone(), Some("https://a.example.com"));

        let new_dest = with_condition(basic.clone(), ios.clone(), Some("https://b.example.com"));
        assert!(update_queues_check(existing.clone(), new_dest).await);

        let new_rule = with_condition(basic.clone(), android, Some("https://a.example.com"));
        assert_ne!(new_rule.policy, existing.policy);
        assert!(!update_queues_check(existing.clone(), new_rule).await);

        let mut none_left = with_condition(basic, ios, None);
        none_left.dest = None;
        assert!(update_queues_check(existing, none_left).await, "former destinations must be dropped");
    }

    #[tokio::test]
    async fn bulk_writes_queue_safety_checks_for_conditional_destinations() {
        let mut route = route_with_domain(Uuid::new_v4(), "abc");
        route.dest = None;
        route.properties.owner_id = Some("owner-1".to_string());
        let without_dest = route.clone();
        let route = with_condition(route, serde_json::json!({}), Some("https://a.example.com"));
        let checks = |queued: &std::sync::Mutex<Vec<&str>>| {
            queued.lock().unwrap().iter().filter(|t| **t == "CheckRouteSafety").count()
        };

        let mut route_repo = MockRouteRepository::new();
        route_repo.expect_bulk_create().returning(|r, _| Ok(r.to_vec()));
        route_repo.expect_bulk_update().returning(|r| Ok(r.to_vec()));
        let stored = route.clone();
        route_repo.expect_get_by_id().returning(move |_| Ok(Some(stored.clone())));
        let (svc, queued) = recording_service(route_repo).await;

        svc.bulk_create(vec![route.clone(), without_dest], "owner-1").await.unwrap();
        assert_eq!(checks(&queued), 1);
        svc.bulk_update(vec![route], "owner-1").await.unwrap();
        assert_eq!(checks(&queued), 2);
    }

    #[tokio::test]
    async fn test_update_not_found() {
        let mut route_repo = MockRouteRepository::new();
        route_repo.expect_get_by_id().returning(|_| Ok(None));

        let svc = service(
            route_repo,
            MockDomainRepository::new(),
            MockOutboxRepository::new(),
            MockWorkspaceRepository::new(),
        )
        .await;

        let err = svc
            .update(Uuid::new_v4(), route_with_domain(Uuid::new_v4(), "abc"), "owner-1")
            .await
            .unwrap_err();
        assert_eq!(err.code, crate::domain::entities::ErrorCode::NotFound);
    }

    #[tokio::test]
    async fn test_update_forbidden_for_non_owner_non_admin() {
        let domain_id = Uuid::new_v4();
        let mut existing = route_with_domain(domain_id, "abc");
        existing.properties.owner_id = Some("owner-1".to_string());
        let route_id = existing.id;

        let mut route_repo = MockRouteRepository::new();
        route_repo.expect_get_by_id().returning(move |_| Ok(Some(existing.clone())));

        let svc = service(
            route_repo,
            MockDomainRepository::new(),
            MockOutboxRepository::new(),
            MockWorkspaceRepository::new(),
        )
        .await;

        let err = svc
            .update(route_id, route_with_domain(domain_id, "abc"), "stranger")
            .await
            .unwrap_err();
        assert_eq!(err.code, crate::domain::entities::ErrorCode::Forbidden);
    }

    // --- delete ---

    #[tokio::test]
    async fn test_delete_removes_route_and_queues_cleanup() {
        let domain_id = Uuid::new_v4();
        let mut route = route_with_domain(domain_id, "abc");
        route.properties.owner_id = Some("owner-1".to_string());
        let route_id = route.id;

        let mut route_repo = MockRouteRepository::new();
        route_repo.expect_get_by_id().returning(move |_| Ok(Some(route.clone())));
        route_repo.expect_delete().returning(|_| Ok(()));

        let mut domain_repo = MockDomainRepository::new();
        domain_repo
            .expect_get_by_id()
            .returning(move |_| Ok(Some(sample_domain("owner-1"))));

        let mut outbox_repo = MockOutboxRepository::new();
        // delete_route_index + delete_route_safety_check
        outbox_repo.expect_create().times(2).returning(|m| Ok(m.clone()));

        let svc = service(route_repo, domain_repo, outbox_repo, MockWorkspaceRepository::new()).await;

        svc.delete(route_id, "owner-1").await.unwrap();
    }

    // --- workspace moves and conversion coverage ---

    fn in_workspace(workspace: Uuid, owner: &str) -> Route {
        let mut route = route_with_domain(Uuid::new_v4(), "a");
        route.properties.owner_id = Some(owner.into());
        route.properties.workspace_id = Some(workspace.to_string());
        route
    }

    #[tokio::test]
    async fn moving_a_route_needs_admin_in_the_target_workspace() {
        let (from, to) = (Uuid::new_v4(), Uuid::new_v4());
        for (role, allowed) in [(None, false), (Some("Member"), false), (Some("Admin"), true), (Some("Owner"), true)] {
            let existing = in_workspace(from, "u");
            let mut route_repo = MockRouteRepository::new();
            let found = existing.clone();
            route_repo.expect_get_by_id().returning(move |_| Ok(Some(found.clone())));
            route_repo.expect_update().times(usize::from(allowed)).returning(|r| Ok(r.clone()));
            let mut domain_repo = MockDomainRepository::new();
            domain_repo.expect_get_by_id().returning(|_| Ok(Some(sample_domain("u"))));
            let mut outbox = MockOutboxRepository::new();
            outbox.expect_create().returning(|m| Ok(m.clone()));
            let mut workspaces = MockWorkspaceRepository::new();
            workspaces.expect_get_by_id().returning(|id| Ok(Some(crate::domain::entities::Workspace { id, ..Default::default() })));
            workspaces.expect_get_membership().returning(move |id, user| {
                assert_eq!(id, to);
                Ok(role.map(|r| UserWorkspace::new(user.to_string(), id, r.to_string())))
            });
            let svc = service(route_repo, domain_repo, outbox, workspaces).await;

            let mut moved = existing.clone();
            moved.properties.workspace_id = Some(to.to_string());
            assert_eq!(svc.update(existing.id, moved, "u").await.is_ok(), allowed, "{role:?}");
        }
    }

    /// Coverage changing while a route is sent makes it be sent again.
    #[tokio::test]
    async fn coverage_changed_while_sending_is_sent_again() {
        let server = MockServer::start().await;
        Mock::given(method("PUT")).respond_with(ResponseTemplate::new(200)).mount(&server).await;
        let mut route_repo = MockRouteRepository::new();
        route_repo.expect_mark_coverage_sent().times(2).returning(|_, _| Ok(Some(true)));
        let svc = RouteService::new(
            Arc::new(route_repo),
            Arc::new(MockDomainRepository::new()),
            Arc::new(MockOutboxRepository::new()),
            Arc::new(ClickRouterClient::new(&ClickRouterSettings { base_url: server.uri(), timeout_ms: 5000 }).unwrap()),
            Arc::new(MockWorkspaceRepository::new()),
            crate::application::services::entitlement_service::tests::no_entitlements(),
        );
        let mut route = in_workspace(Uuid::new_v4(), "u");
        route.properties.route_id = Some(route.id.to_string());
        svc.propagate_route(&route, &sample_domain("u")).await.unwrap();

        let sent: Vec<bool> = server.received_requests().await.unwrap().iter()
            .map(|r| r.body_json::<serde_json::Value>().unwrap()["properties"]["trackConversions"] == true)
            .collect();
        assert_eq!(sent, [false, true]);
    }

    /// An outage ends the run early, and the next one continues after it.
    #[tokio::test]
    async fn sending_coverage_stops_during_an_outage() {
        let server = MockServer::start().await;
        Mock::given(method("PUT")).respond_with(ResponseTemplate::new(503)).mount(&server).await;
        let mut ids: Vec<Uuid> = (0..20).map(|_| Uuid::new_v4()).collect();
        ids.sort();
        let mut route_repo = MockRouteRepository::new();
        let pending = ids.clone();
        route_repo.expect_pending_coverage().returning(move |_, _| Ok(pending.clone()));
        route_repo.expect_get_by_id().times(5).returning(|id| Ok(Some(Route { id, ..in_workspace(Uuid::new_v4(), "u") })));
        route_repo.expect_mark_coverage_sent().never();
        let mut domain_repo = MockDomainRepository::new();
        domain_repo.expect_get_by_id().returning(|_| Ok(Some(sample_domain("u"))));
        let svc = RouteService::new(
            Arc::new(route_repo),
            Arc::new(domain_repo),
            Arc::new(MockOutboxRepository::new()),
            Arc::new(ClickRouterClient::new(&ClickRouterSettings { base_url: server.uri(), timeout_ms: 5000 }).unwrap()),
            Arc::new(MockWorkspaceRepository::new()),
            crate::application::services::entitlement_service::tests::no_entitlements(),
        );
        assert_eq!(svc.send_pending_coverage(Uuid::nil()).await.unwrap(), CoverageProgress::Stalled(ids[4]));
    }

    /// The router only finds lowercase links.
    #[tokio::test]
    async fn links_are_saved_in_lowercase() {
        for bulk in [false, true] {
            let mut route_repo = MockRouteRepository::new();
            route_repo.expect_link_exists().withf(|_, link| link == "sale-é").returning(|_, _| Ok(false));
            route_repo.expect_create().returning(|r, _| Ok(r.clone()));
            route_repo.expect_bulk_create().returning(|r, _| Ok(r.to_vec()));
            let mut domain_repo = MockDomainRepository::new();
            domain_repo.expect_get_by_id().returning(|_| Ok(Some(sample_domain("u"))));
            let mut outbox = MockOutboxRepository::new();
            outbox.expect_create().returning(|m| Ok(m.clone()));
            let svc = service(route_repo, domain_repo, outbox, MockWorkspaceRepository::new()).await;
            let route = route_with_domain(Uuid::new_v4(), "SALE-é");
            let saved = if bulk {
                svc.bulk_create(vec![route], "u").await.unwrap().remove(0)
            } else {
                svc.create(route, "u").await.unwrap()
            };
            assert_eq!(saved.link, "sale-é");
        }
    }

    // --- plan suspension of domains ---

    fn suspended_domain() -> RouteDomain {
        RouteDomain { suspended_by_plan: true, ..sample_domain("u") }
    }

    async fn sent_statuses(server: &MockServer) -> Vec<String> {
        server.received_requests().await.unwrap().iter()
            .flat_map(|r| {
                let body: serde_json::Value = r.body_json().unwrap();
                match body {
                    serde_json::Value::Array(items) => items,
                    one => vec![one],
                }
            })
            .map(|r| r["status"].as_str().unwrap().to_string())
            .collect()
    }

    #[test]
    fn served_blocks_only_on_suspended_domains_and_keeps_stored_status() {
        let mut spam = route_with_domain(Uuid::new_v4(), "a");
        spam.status = RouteStatus::Blocked(BlockedReason::Reasoned("spam".into()));
        assert_eq!(served(&spam, &sample_domain("u")).status, spam.status, "a restore keeps safety blocks");
        let active = route_with_domain(Uuid::new_v4(), "b");
        assert_eq!(served(&active, &sample_domain("u")).status, RouteStatus::Active);
        assert!(!served(&active, &suspended_domain()).status.is_active());
        assert_eq!(active.status, RouteStatus::Active, "the stored route is untouched");
    }

    /// After an administrator's unblock the route is stored active.
    #[tokio::test]
    async fn admin_unblock_on_a_suspended_domain_still_sends_blocked() {
        let server = MockServer::start().await;
        Mock::given(method("PUT")).respond_with(ResponseTemplate::new(200)).mount(&server).await;
        let unblocked = in_workspace(Uuid::new_v4(), "u");
        let mut route_repo = MockRouteRepository::new();
        let found = unblocked.clone();
        route_repo.expect_get_by_id().returning(move |_| Ok(Some(found.clone())));
        route_repo.expect_mark_coverage_sent().returning(|_, _| Ok(None));
        let mut domain_repo = MockDomainRepository::new();
        domain_repo.expect_get_by_id().returning(|_| Ok(Some(suspended_domain())));
        let mut workspaces = MockWorkspaceRepository::new();
        workspaces.expect_get_by_id().returning(|id| Ok(Some(crate::domain::entities::Workspace { id, ..Default::default() })));
        workspaces.expect_get_membership().returning(|w, u| Ok(Some(UserWorkspace::new(u.into(), w, "Owner".into()))));
        let svc = RouteService::new(
            Arc::new(route_repo),
            Arc::new(domain_repo),
            Arc::new(MockOutboxRepository::new()),
            Arc::new(ClickRouterClient::new(&ClickRouterSettings { base_url: server.uri(), timeout_ms: 5000 }).unwrap()),
            Arc::new(workspaces),
            crate::application::services::entitlement_service::tests::no_entitlements(),
        );
        svc.sync_route(unblocked.id).await.unwrap();
        assert_eq!(sent_statuses(&server).await, ["Blocked: plan"], "the router still blocks it");
    }

    #[tokio::test]
    async fn sync_domain_routes_resends_every_page() {
        let server = MockServer::start().await;
        Mock::given(method("PUT")).respond_with(ResponseTemplate::new(200)).mount(&server).await;
        let mut route_repo = MockRouteRepository::new();
        route_repo.expect_list().returning(|page, size, filters| {
            assert!(filters.domain_id.is_some());
            let n = if page == 1 { size } else { 3 };
            let items = (0..n).map(|i| route_with_domain(Uuid::new_v4(), &format!("l{page}-{i}"))).collect();
            Ok(PaginatedResult { items, total_count: (size + 3) as i64, page, page_size: size })
        });
        let mut domain_repo = MockDomainRepository::new();
        domain_repo.expect_get_by_id().returning(|_| Ok(Some(suspended_domain())));
        let svc = RouteService::new(
            Arc::new(route_repo),
            Arc::new(domain_repo),
            Arc::new(MockOutboxRepository::new()),
            Arc::new(ClickRouterClient::new(&ClickRouterSettings { base_url: server.uri(), timeout_ms: 5000 }).unwrap()),
            Arc::new(MockWorkspaceRepository::new()),
            crate::application::services::entitlement_service::tests::no_entitlements(),
        );
        svc.sync_domain_routes(Uuid::new_v4()).await.unwrap();
        let statuses = sent_statuses(&server).await;
        assert_eq!(statuses.len(), 203);
        assert!(statuses.iter().all(|s| s == "Blocked: plan"));
        assert_eq!(server.received_requests().await.unwrap().len(), 2, "sent in two batches");
    }

    // --- plan suspension of routes ---

    fn suspended_route() -> Route {
        Route { suspended_by_plan: true, ..in_workspace(Uuid::new_v4(), "u") }
    }

    /// The service over `routes`, all owned by "owner", sending to `server`.
    fn owner_service(server: &MockServer, routes: Vec<Route>) -> RouteService {
        let mut route_repo = MockRouteRepository::new();
        let ids: Vec<Uuid> = routes.iter().map(|r| r.id).collect();
        route_repo.expect_owned_route_ids().returning(move |owner, after, _| {
            assert_eq!(owner, "owner");
            Ok(if after.is_none() { ids.clone() } else { vec![] })
        });
        route_repo.expect_get_by_id().returning(move |id| Ok(routes.iter().find(|r| r.id == id).cloned()));
        let mut domain_repo = MockDomainRepository::new();
        domain_repo.expect_get_by_id().times(1).returning(|_| Ok(Some(sample_domain("owner"))));
        RouteService::new(
            Arc::new(route_repo),
            Arc::new(domain_repo),
            Arc::new(MockOutboxRepository::new()),
            Arc::new(ClickRouterClient::new(&ClickRouterSettings { base_url: server.uri(), timeout_ms: 5000 }).unwrap()),
            Arc::new(MockWorkspaceRepository::new()),
            crate::application::services::entitlement_service::tests::no_entitlements(),
        )
    }

    /// An owner's active, safety-blocked and plan-suspended routes, on one domain.
    fn owner_routes(owner_blocked: bool) -> Vec<Route> {
        let domain = Uuid::new_v4();
        let route = |link: &str| Route { owner_blocked, ..route_with_domain(domain, link) };
        vec![
            route("active"),
            Route { status: RouteStatus::Blocked(BlockedReason::Reasoned("MALWARE".into())), ..route("unsafe") },
            Route { suspended_by_plan: true, ..route("over-plan") },
        ]
    }

    async fn sent_by_link(server: &MockServer) -> Vec<(String, String)> {
        let mut sent: Vec<(String, String)> = server.received_requests().await.unwrap().iter()
            .flat_map(|r| match r.body_json::<serde_json::Value>().unwrap() {
                serde_json::Value::Array(items) => items,
                one => vec![one],
            })
            .map(|r| (r["link"].as_str().unwrap().to_string(), r["status"].as_str().unwrap().to_string()))
            .collect();
        sent.sort();
        sent
    }

    #[tokio::test]
    async fn blocking_an_owner_sends_all_their_routes_blocked_by_admin() {
        let server = MockServer::start().await;
        Mock::given(wiremock::matchers::any()).respond_with(ResponseTemplate::new(200)).mount(&server).await;
        owner_service(&server, owner_routes(true)).sync_owner_routes("owner").await.unwrap();
        assert_eq!(
            sent_by_link(&server).await,
            [
                ("example.com%2Factive".into(), "Blocked: admin".into()),
                ("example.com%2Fover-plan".into(), "Blocked: admin".into()),
                ("example.com%2Funsafe".into(), "Blocked: admin".into()),
            ]
        );
        assert_eq!(server.received_requests().await.unwrap().len(), 1, "one batch per domain");
    }

    #[tokio::test]
    async fn unblocking_an_owner_keeps_safety_and_plan_blocks() {
        let server = MockServer::start().await;
        Mock::given(wiremock::matchers::any()).respond_with(ResponseTemplate::new(200)).mount(&server).await;
        owner_service(&server, owner_routes(false)).sync_owner_routes("owner").await.unwrap();
        assert_eq!(
            sent_by_link(&server).await,
            [
                ("example.com%2Factive".into(), "Active".into()),
                ("example.com%2Fover-plan".into(), "Blocked: plan".into()),
                ("example.com%2Funsafe".into(), "Blocked: MALWARE".into()),
            ]
        );
    }

    fn sending_service(server: &MockServer, route: Route) -> RouteService {
        let mut route_repo = MockRouteRepository::new();
        route_repo.expect_get_by_id().returning(move |_| Ok(Some(route.clone())));
        route_repo.expect_update().returning(|r| Ok(r.clone()));
        route_repo.expect_mark_coverage_sent().returning(|_, _| Ok(None));
        let mut domain_repo = MockDomainRepository::new();
        domain_repo.expect_get_by_id().returning(|_| Ok(Some(sample_domain("u"))));
        let mut workspaces = MockWorkspaceRepository::new();
        workspaces.expect_get_by_id().returning(|id| Ok(Some(crate::domain::entities::Workspace { id, ..Default::default() })));
        workspaces.expect_get_membership().returning(|w, u| Ok(Some(UserWorkspace::new(u.into(), w, "Owner".into()))));
        RouteService::new(
            Arc::new(route_repo),
            Arc::new(domain_repo),
            Arc::new(MockOutboxRepository::new()),
            Arc::new(ClickRouterClient::new(&ClickRouterSettings { base_url: server.uri(), timeout_ms: 5000 }).unwrap()),
            Arc::new(workspaces),
            crate::application::services::entitlement_service::tests::no_entitlements(),
        )
    }

    /// Every combination of admin block, blocked owner, plan suspension and
    /// safety block, and the reason the router gets.
    #[test]
    fn served_puts_admin_blocks_first_then_plan_then_the_stored_status() {
        let admin = RouteStatus::Blocked(BlockedReason::Reasoned(ADMIN_BLOCK_REASON.into()));
        let plan = RouteStatus::Blocked(BlockedReason::Reasoned(PLAN_BLOCK_REASON.into()));
        let malware = RouteStatus::Blocked(BlockedReason::Reasoned("MALWARE".into()));
        for admin_blocked in [false, true] {
            for owner_blocked in [false, true] {
                for suspended in [false, true] {
                    for domain_suspended in [false, true] {
                        for safety in [false, true] {
                            let route = Route {
                                admin_blocked,
                                owner_blocked,
                                suspended_by_plan: suspended,
                                status: if safety { malware.clone() } else { RouteStatus::Active },
                                ..route_with_domain(Uuid::new_v4(), "x")
                            };
                            let domain = RouteDomain { suspended_by_plan: domain_suspended, ..sample_domain("u") };
                            let expected = if admin_blocked || owner_blocked {
                                &admin
                            } else if suspended || domain_suspended {
                                &plan
                            } else {
                                &route.status
                            };
                            let sent = served(&route, &domain);
                            assert_eq!(
                                &sent.status, expected,
                                "admin={admin_blocked} owner={owner_blocked} plan={suspended}/{domain_suspended} safety={safety}"
                            );
                            // The variants go out blocked with their main route.
                            assert!(sent.build_family().iter().all(|r| &r.status == expected));
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn admin_blocks_are_never_sent_as_fields() {
        let route = Route { admin_blocked: true, owner_blocked: true, ..route_with_domain(Uuid::new_v4(), "x") };
        let json = serde_json::to_value(&route).unwrap();
        for field in ["admin_blocked", "adminBlocked", "owner_blocked", "ownerBlocked"] {
            assert!(json.get(field).is_none(), "{field}");
        }
    }

    /// A safety check that passes, or a plan restore, keeps an admin's block.
    #[tokio::test]
    async fn sync_route_sends_an_admin_blocked_route_as_blocked_by_admin() {
        let server = MockServer::start().await;
        Mock::given(method("PUT")).respond_with(ResponseTemplate::new(200)).mount(&server).await;
        // Active (its safety check passed), not suspended (the plan restored it).
        let route = Route { admin_blocked: true, ..in_workspace(Uuid::new_v4(), "u") };
        let id = route.id;
        let svc = sending_service(&server, route);
        svc.sync_route(id).await.unwrap();
        let body: serde_json::Value = server.received_requests().await.unwrap()[0].body_json().unwrap();
        assert_eq!(body["status"], "Blocked: admin");
    }

    #[test]
    fn served_blocks_a_suspended_route_and_keeps_stored_status() {
        let route = suspended_route();
        let sent = served(&route, &sample_domain("u"));
        assert_eq!(sent.status, RouteStatus::Blocked(BlockedReason::Reasoned(PLAN_BLOCK_REASON.into())));
        assert_eq!(route.status, RouteStatus::Active, "the stored route is untouched");

        // Restored: a safety block set meanwhile is still there.
        let mut restored = route_with_domain(Uuid::new_v4(), "a");
        restored.status = RouteStatus::Blocked(BlockedReason::Reasoned("spam".into()));
        assert_eq!(served(&restored, &sample_domain("u")).status, restored.status);
    }

    #[test]
    fn suspended_route_is_never_sent_as_a_field() {
        let json = serde_json::to_value(suspended_route()).unwrap();
        assert!(json.get("suspended_by_plan").is_none() && json.get("suspendedByPlan").is_none());
    }

    #[tokio::test]
    async fn sync_route_sends_a_suspended_route_as_blocked() {
        let server = MockServer::start().await;
        Mock::given(method("PUT")).respond_with(ResponseTemplate::new(200)).mount(&server).await;
        let svc = sending_service(&server, suspended_route());
        svc.sync_route(Uuid::new_v4()).await.unwrap();
        assert_eq!(sent_statuses(&server).await, ["Blocked: plan"]);
    }

    /// After an administrator's unblock the route is stored active.
    #[tokio::test]
    async fn admin_unblock_on_a_suspended_route_still_sends_blocked() {
        let server = MockServer::start().await;
        Mock::given(method("PUT")).respond_with(ResponseTemplate::new(200)).mount(&server).await;
        let route = suspended_route();
        let id = route.id;
        let svc = sending_service(&server, route);
        svc.sync_route(id).await.unwrap();
        assert_eq!(sent_statuses(&server).await, ["Blocked: plan"], "the router still blocks it");
    }

    #[tokio::test]
    async fn suspended_workspace_is_read_only() {
        use crate::domain::entities::{EntitlementKey, EntitlementValue, ErrorCode, Plan, ResourceUsage, Workspace};
        use crate::domain::traits::{MockPlanRepository, UserPlan};

        let workspace = Uuid::new_v4();
        let existing = in_workspace(workspace, "owner");
        let mut route_repo = MockRouteRepository::new();
        let found = existing.clone();
        route_repo.expect_get_by_id().returning(move |_| Ok(Some(found.clone())));
        let mut workspaces = MockWorkspaceRepository::new();
        workspaces.expect_get_membership().returning(|w, u| Ok(Some(UserWorkspace::new(u.into(), w, "Admin".into()))));
        workspaces.expect_get_by_id().returning(|id| Ok(Some(Workspace { id, suspended_by_plan: true, ..Default::default() })));
        workspaces.expect_user_has_access().returning(|_, _| Ok(true));
        workspaces.expect_get_owner_user_id().returning(|_| Ok(Some("owner".into())));
        let workspaces: Arc<dyn WorkspaceRepository> = Arc::new(workspaces);
        let mut plans = MockPlanRepository::new();
        plans.expect_user_plan().returning(|_| Ok(Some(UserPlan {
            plan: Plan {
                id: Uuid::nil(), key: "free".into(), name: "Free".into(), price: None, is_default: true,
                entitlements: [(EntitlementKey::Workspaces, EntitlementValue::Limit(Some(1)))].into(),
                created_at: chrono::Utc::now(), updated_at: chrono::Utc::now(),
            },
            grants: vec![],
        })));
        plans.expect_workspace_usage().returning(|_| Ok(ResourceUsage { used: 2, suspended: 1 }));
        let svc = RouteService::new(
            Arc::new(route_repo),
            Arc::new(MockDomainRepository::new()),
            Arc::new(MockOutboxRepository::new()),
            ok_click_router().await,
            workspaces.clone(),
            Arc::new(EntitlementService::new(Arc::new(plans), workspaces)),
        );

        let err = svc.update(existing.id, existing.clone(), "admin").await.unwrap_err();
        assert_eq!(err.code, ErrorCode::UpgradeRequired);
        let denial = err.entitlement.unwrap();
        assert_eq!((denial.key.as_str(), denial.usage), ("workspaces", Some(2)));
        assert_eq!(svc.delete(existing.id, "admin").await.unwrap_err().code, ErrorCode::UpgradeRequired);
        // Reading still works.
        svc.get_by_id(existing.id, "admin").await.unwrap();
    }
}
