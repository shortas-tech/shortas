//! Route repository implementation using SQLx.

use async_trait::async_trait;
use sqlx::{AssertSqlSafe, PgPool, Row};
use uuid::Uuid;

use std::collections::BTreeMap;

use super::conversion_repo::queue_propagation;
use super::{plan_limits, plan_repo, route_coverage};
use crate::domain::entities::{
    ApiError, OutboxMessage, DestinationFormat, Result, Route, RouteProperties, RouteStatus,
    RoutingPolicy, RoutingTerminal,
};
use crate::domain::traits::{PaginatedResult, RouteFilters, RouteInfo, RouteRepository};

/// PostgreSQL route repository.
pub struct PgRouteRepository {
    pool: PgPool,
}

/// The workspace was deleted while a route was being put in it.
fn insert_error(e: sqlx::Error) -> ApiError {
    match e.as_database_error().and_then(|d| d.constraint()) {
        Some("route_properties_workspace_id_fkey") => ApiError::conflict("The workspace no longer exists"),
        _ => ApiError::internal(e.to_string()),
    }
}

impl PgRouteRepository {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    /// Inserts a route and its properties, and updates stats and coverage,
    /// inside the caller's transaction.
    async fn insert_in(tx: &mut sqlx::Transaction<'_, sqlx::Postgres>, route: &Route) -> Result<()> {
        route_coverage::lock_for_route(tx, route.properties.workspace_id).await?;

        // Insert route
        let policy_json = serde_json::to_string(&route.policy).unwrap_or_default();

        sqlx::query(
            r#"
            INSERT INTO routes (id, switch, link, dest, dest_format, code, ttl, status, terminal, policy_json, domain_id, status_reason)
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12)
            "#,
        )
        .bind(route.id)
        .bind(&route.switch)
        .bind(&route.link)
        .bind(&route.dest)
        .bind(format!("{:?}", route.dest_format))
        .bind(route.code.map(|c| c as i32))
        .bind(route.ttl.map(|t| t as i64))
        .bind(route.status.as_str())
        .bind(format!("{:?}", route.terminal))
        .bind(&policy_json)
        .bind(route.domain_id)
        .bind(route.status.reason())
        .execute(&mut **tx)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;

        // Insert properties
        let scripts_json = serde_json::to_string(&route.properties.scripts).unwrap_or_else(|_| "[]".to_string());
        let tags_json = serde_json::to_string(&route.properties.tags).unwrap_or_else(|_| "[]".to_string());
        let custom_json = serde_json::to_string(&route.properties.custom).unwrap_or_else(|_| "{}".to_string());
        let native_json = serde_json::to_string(&route.properties.native).unwrap_or_else(|_| "{}".to_string());
        let bundling_json = serde_json::to_string(&route.properties.bundling).unwrap_or_else(|_| "{}".to_string());
        let qr_settings_json = serde_json::to_string(&route.properties.qr_settings).unwrap_or_else(|_| "null".to_string());

        sqlx::query(
            r#"
            INSERT INTO route_properties (id, route_id, domain_id, owner_id, creator_id, workspace_id,
                scripts_json, tags_json, custom_json, native_json, bundling_json, qr_settings_json,
                opengraph, allow_debug, conversion_opt_out, og_title, og_description, og_image_url)
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17, $18)
            "#,
        )
        .bind(Uuid::new_v4())
        .bind(route.id)
        .bind(route.domain_id)
        .bind(&route.properties.owner_id)
        .bind(&route.properties.creator_id)
        .bind(route.properties.workspace_id)
        .bind(&scripts_json)
        .bind(&tags_json)
        .bind(&custom_json)
        .bind(&native_json)
        .bind(&bundling_json)
        .bind(&qr_settings_json)
        .bind(route.properties.opengraph)
        .bind(route.properties.allow_debug)
        .bind(route.properties.conversion_opt_out)
        .bind(&route.properties.og_title)
        .bind(&route.properties.og_description)
        .bind(&route.properties.og_image_url)
        .execute(&mut **tx)
        .await
        .map_err(insert_error)?;
        route_coverage::refresh_route(tx, route.id).await?;

        // Keep workspace_stats/domain_stats in sync in the same transaction
        // as the insert. Only "main" rows are counted - a route's family
        // (conditional branches) share one DB row per `create()` call, but
        // the `switch` column can still carry a non-"main" value for other
        // cases, and list()/count_by_domain()/count_by_workspace() all
        // filter on switch = 'main' too, so stats must match that.
        if route.switch == "main" {
            if let Some(domain_id) = route.domain_id {
                Self::adjust_domain_stats(tx, domain_id, 1).await?;
            }
            Self::adjust_workspace_route_stats(tx, route.properties.workspace_id, 1, route.status.is_active())
                .await?;
        }

        Ok(())
    }

    /// Map database row to Route entity.
    fn map_row(row: &sqlx::postgres::PgRow) -> Result<Route> {
        let id: Uuid = row.try_get("id").map_err(|e| ApiError::internal(e.to_string()))?;
        let switch: String = row.try_get("switch").unwrap_or_default();
        let link: String = row.try_get("link").unwrap_or_default();
        let dest: Option<String> = row.try_get("dest").ok();
        let dest_format_str: String = row.try_get("dest_format").unwrap_or_else(|_| "Http".to_string());
        let code: Option<i32> = row.try_get("code").ok();
        let ttl: Option<i64> = row.try_get("ttl").ok();
        let status_str: String = row.try_get("status").unwrap_or_else(|_| "Active".to_string());
        let terminal_str: String = row.try_get("terminal").unwrap_or_else(|_| "External".to_string());
        let policy_json: String = row.try_get("policy_json").unwrap_or_else(|_| r#"{"type":"Basic"}"#.to_string());
        let _properties_id: Option<Uuid> = row.try_get("properties_id").ok();
        let domain_id: Option<Uuid> = row.try_get("domain_id").ok();

        // Parse properties from joined columns
        let properties = RouteProperties {
            route_id: row.try_get::<Uuid, _>("prop_route_id").ok().map(|u| u.to_string()),
            domain_id: row.try_get::<Option<Uuid>, _>("prop_domain_id").ok().flatten().map(|u| u.to_string()),
            owner_id: row.try_get("owner_id").ok(),
            creator_id: row.try_get("creator_id").ok(),
            workspace_id: row.try_get("workspace_id").map_err(|e| ApiError::internal(e.to_string()))?,
            scripts: row
                .try_get::<String, _>("scripts_json")
                .ok()
                .and_then(|s| serde_json::from_str(&s).ok()),
            tags: row
                .try_get::<String, _>("tags_json")
                .ok()
                .and_then(|s| serde_json::from_str(&s).ok()),
            custom: row
                .try_get::<String, _>("custom_json")
                .ok()
                .and_then(|s| serde_json::from_str(&s).ok()),
            native: row
                .try_get::<String, _>("native_json")
                .ok()
                .and_then(|s| serde_json::from_str(&s).ok()),
            bundling: row
                .try_get::<String, _>("bundling_json")
                .ok()
                .and_then(|s| serde_json::from_str(&s).ok()),
            qr_settings: row
                .try_get::<String, _>("qr_settings_json")
                .ok()
                .and_then(|s| serde_json::from_str(&s).ok()),
            opengraph: row.try_get("opengraph").unwrap_or(false),
            allow_debug: row.try_get("allow_debug").unwrap_or(false),
            conversion_opt_out: row.try_get("conversion_opt_out").unwrap_or(false),
            track_conversions: row.try_get("track_conversions").unwrap_or(false),
            og_title: row.try_get("og_title").ok().flatten(),
            og_description: row.try_get("og_description").ok().flatten(),
            og_image_url: row.try_get("og_image_url").ok().flatten(),
        };

        let dest_format = match dest_format_str.as_str() {
            "Native" => DestinationFormat::Native,
            _ => DestinationFormat::Http,
        };

        let terminal = match terminal_str.as_str() {
            "Internal" => RoutingTerminal::Internal,
            "Middleware" => RoutingTerminal::Middleware,
            _ => RoutingTerminal::External,
        };

        let status = RouteStatus::from_stored(&status_str, row.try_get("status_reason").ok().flatten());

        let policy: RoutingPolicy = serde_json::from_str(&policy_json).unwrap_or_default();

        Ok(Route {
            id,
            switch,
            link,
            dest,
            dest_format,
            code: code.map(|c| c as u16),
            ttl: ttl.map(|t| t as u64),
            status,
            terminal,
            policy,
            properties,
            domain_id,
            suspended_by_plan: row.try_get("suspended_by_plan").unwrap_or(false),
            admin_blocked: row
                .try_get::<Option<chrono::DateTime<chrono::Utc>>, _>("admin_blocked_at")
                .ok()
                .flatten()
                .is_some(),
            owner_blocked: row.try_get("owner_blocked").unwrap_or(false),
        })
    }

    /// Locks a route's row and returns its switch and status. Not found when it
    /// isn't in `workspace`.
    async fn hold_in_workspace(
        tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
        id: Uuid,
        workspace: Uuid,
    ) -> Result<(String, String)> {
        let held: Option<(String, String, Uuid)> = sqlx::query_as(
            "SELECT r.switch, r.status, p.workspace_id FROM routes r \
             JOIN route_properties p ON p.route_id = r.id WHERE r.id = $1 FOR UPDATE OF r",
        )
        .bind(id)
        .fetch_optional(&mut **tx)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;
        match held {
            Some((switch, status, current)) if current == workspace => Ok((switch, status)),
            _ => Err(ApiError::not_found("Route", &id.to_string())),
        }
    }

    /// Apply a route-count delta to a domain's stats row. A plain `UPDATE`
    /// (not an upsert) by design: every real domain gets a `domain_stats`
    /// row at creation time (and the initial migration backfilled existing
    /// ones), so a missing row means a stale/invalid id - safe to no-op
    /// rather than risk aborting the caller's transaction on an INSERT's FK
    /// violation.
    async fn adjust_domain_stats(
        tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
        domain_id: Uuid,
        route_delta: i64,
    ) -> Result<()> {
        sqlx::query(
            "UPDATE domain_stats SET route_count = route_count + $2, updated_at = NOW() WHERE domain_id = $1",
        )
        .bind(domain_id)
        .bind(route_delta)
        .execute(&mut **tx)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;
        Ok(())
    }

    /// Apply a route-count delta to a workspace's stats row, attributing
    /// the same magnitude to the active or blocked bucket depending on
    /// `is_active`. Same plain-`UPDATE`, no-op-if-missing rationale as
    /// `adjust_domain_stats`.
    async fn adjust_workspace_route_stats(
        tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
        workspace_id: Uuid,
        route_delta: i64,
        is_active: bool,
    ) -> Result<()> {
        sqlx::query(
            r#"
            UPDATE workspace_stats
            SET route_count = route_count + $2,
                active_route_count = active_route_count + CASE WHEN $3 THEN $2 ELSE 0 END,
                blocked_route_count = blocked_route_count + CASE WHEN $3 THEN 0 ELSE $2 END,
                updated_at = NOW()
            WHERE workspace_id = $1
            "#,
        )
        .bind(workspace_id)
        .bind(route_delta)
        .bind(is_active)
        .execute(&mut **tx)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;
        Ok(())
    }
}

#[async_trait]
impl RouteRepository for PgRouteRepository {
    async fn get_by_id(&self, id: Uuid) -> Result<Option<Route>> {
        let row = sqlx::query(
            r#"
            SELECT r.*,
                   p.id as properties_id, p.route_id as prop_route_id, p.domain_id as prop_domain_id,
                   p.owner_id, p.creator_id, p.workspace_id,
                   p.scripts_json, p.tags_json, p.custom_json, p.native_json,
                   p.bundling_json, p.qr_settings_json, p.opengraph, p.allow_debug, p.conversion_opt_out, p.track_conversions,
                   p.og_title, p.og_description, p.og_image_url,
                   EXISTS (SELECT 1 FROM users bu WHERE bu.blocked_at IS NOT NULL AND bu.id = COALESCE(
                       (SELECT uw.user_id FROM user_workspaces uw
                        WHERE uw.workspace_id = p.workspace_id AND uw.role = 'Owner' LIMIT 1),
                       p.owner_id)) AS owner_blocked
            FROM routes r
            LEFT JOIN route_properties p ON r.id = p.route_id
            WHERE r.id = $1
            "#,
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;

        match row {
            Some(r) => Ok(Some(Self::map_row(&r)?)),
            None => Ok(None),
        }
    }

    async fn get_route_info_by_ids(&self, ids: &[Uuid]) -> Result<Vec<RouteInfo>> {
        if ids.is_empty() {
            return Ok(Vec::new());
        }

        let rows = sqlx::query(
            r#"
            SELECT r.id, r.link, d.name as domain_name
            FROM routes r
            LEFT JOIN route_domains d ON r.domain_id = d.id
            WHERE r.id = ANY($1)
            "#,
        )
        .bind(ids)
        .fetch_all(&self.pool)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;

        Ok(rows
            .iter()
            .filter_map(|row| {
                let id: Uuid = row.try_get("id").ok()?;
                let link: String = row.try_get("link").ok()?;
                let domain_name: Option<String> = row.try_get("domain_name").ok();
                Some(RouteInfo { id, link, domain_name })
            })
            .collect())
    }

    async fn get_by_domain_and_path<'a>(
        &self,
        domain: &str,
        path: &str,
        switch: Option<&'a str>,
    ) -> Result<Option<Route>> {
        let switch_val = switch.unwrap_or("main");

        let row = sqlx::query(
            r#"
            SELECT r.*,
                   p.id as properties_id, p.route_id as prop_route_id, p.domain_id as prop_domain_id,
                   p.owner_id, p.creator_id, p.workspace_id,
                   p.scripts_json, p.tags_json, p.custom_json, p.native_json,
                   p.bundling_json, p.qr_settings_json, p.opengraph, p.allow_debug, p.conversion_opt_out, p.track_conversions,
                   p.og_title, p.og_description, p.og_image_url,
                   EXISTS (SELECT 1 FROM users bu WHERE bu.blocked_at IS NOT NULL AND bu.id = COALESCE(
                       (SELECT uw.user_id FROM user_workspaces uw
                        WHERE uw.workspace_id = p.workspace_id AND uw.role = 'Owner' LIMIT 1),
                       p.owner_id)) AS owner_blocked
            FROM routes r
            LEFT JOIN route_properties p ON r.id = p.route_id
            JOIN route_domains d ON r.domain_id = d.id
            WHERE LOWER(d.name) = LOWER($1) AND r.link = $2 AND r.switch = $3
            "#,
        )
        .bind(domain)
        .bind(path)
        .bind(switch_val)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;

        match row {
            Some(r) => Ok(Some(Self::map_row(&r)?)),
            None => Ok(None),
        }
    }

    async fn list(
        &self,
        page: i32,
        page_size: i32,
        filters: RouteFilters,
    ) -> Result<PaginatedResult<Route>> {
        let offset = (page - 1) * page_size;

        // Build query with optional filters using COALESCE pattern
        // This avoids dynamic parameter binding issues
        let count_row = sqlx::query(
            r#"
            SELECT COUNT(*) as count
            FROM routes r
            LEFT JOIN route_properties p ON r.id = p.route_id
            WHERE r.switch = 'main'
              AND ($1::text IS NULL OR r.status = $1)
              AND ($2::uuid IS NULL OR p.workspace_id = $2)
              AND ($3::uuid IS NULL OR r.domain_id = $3)
              AND ($4::text IS NULL OR r.link ILIKE $4 OR r.dest ILIKE $4)
              AND ($5::uuid[] IS NULL OR r.id = ANY($5))
            "#,
        )
        .bind(filters.status.as_deref())
        .bind(filters.workspace_id)
        .bind(filters.domain_id)
        .bind(filters.search.as_ref().map(|s| format!("%{}%", s)))
        .bind(filters.ids.as_deref())
        .fetch_one(&self.pool)
        .await
        .map_err(|e| {
            tracing::error!("Failed to count routes: {}", e);
            ApiError::internal(e.to_string())
        })?;

        let total_count: i64 = count_row.try_get("count").unwrap_or(0);

        // Data query. The ORDER BY comes from a fixed list (RouteSort), never
        // from request text.
        let data_sql = format!(
            r#"
            SELECT r.*,
                   p.id as properties_id, p.route_id as prop_route_id, p.domain_id as prop_domain_id,
                   p.owner_id, p.creator_id, p.workspace_id,
                   p.scripts_json, p.tags_json, p.custom_json, p.native_json,
                   p.bundling_json, p.qr_settings_json, p.opengraph, p.allow_debug, p.conversion_opt_out, p.track_conversions,
                   p.og_title, p.og_description, p.og_image_url,
                   EXISTS (SELECT 1 FROM users bu WHERE bu.blocked_at IS NOT NULL AND bu.id = COALESCE(
                       (SELECT uw.user_id FROM user_workspaces uw
                        WHERE uw.workspace_id = p.workspace_id AND uw.role = 'Owner' LIMIT 1),
                       p.owner_id)) AS owner_blocked
            FROM routes r
            LEFT JOIN route_properties p ON r.id = p.route_id
            WHERE r.switch = 'main'
              AND ($1::text IS NULL OR r.status = $1)
              AND ($2::uuid IS NULL OR p.workspace_id = $2)
              AND ($3::uuid IS NULL OR r.domain_id = $3)
              AND ($4::text IS NULL OR r.link ILIKE $4 OR r.dest ILIKE $4)
              AND ($5::uuid[] IS NULL OR r.id = ANY($5))
            ORDER BY {order_by}
            LIMIT $6 OFFSET $7
            "#,
            order_by = filters.sort.order_by(),
        );
        let rows = sqlx::query(AssertSqlSafe(data_sql))
        .bind(filters.status.as_deref())
        .bind(filters.workspace_id)
        .bind(filters.domain_id)
        .bind(filters.search.as_ref().map(|s| format!("%{}%", s)))
        .bind(filters.ids.as_deref())
        .bind(page_size)
        .bind(offset)
        .fetch_all(&self.pool)
        .await
        .map_err(|e| {
            tracing::error!("Failed to list routes: {}", e);
            ApiError::internal(e.to_string())
        })?;

        let routes: Vec<Route> = rows
            .iter()
            .filter_map(|r| Self::map_row(r).ok())
            .collect();

        Ok(PaginatedResult::new(routes, total_count, page, page_size))
    }

    async fn create(&self, route: &Route, route_limit: Option<u64>) -> Result<Route> {
        let mut tx = self.pool.begin().await.map_err(|e| ApiError::internal(e.to_string()))?;
        // The owner lock comes before the coverage lock, in the same order
        // as reconcile, so the two cannot deadlock.
        if let Some(owner) = route.properties.owner_id.as_deref() {
            plan_limits::guard_routes(&mut tx, owner, route_limit, u64::from(route.switch == "main")).await?;
        }
        Self::insert_in(&mut tx, route).await?;
        tx.commit().await.map_err(|e| ApiError::internal(e.to_string()))?;

        // Return the created route
        self.get_by_id(route.id)
            .await?
            .ok_or_else(|| ApiError::internal("Failed to retrieve created route"))
    }

    async fn update(&self, route: &Route) -> Result<Route> {
        let mut tx = self.pool.begin().await.map_err(|e| ApiError::internal(e.to_string()))?;
        route_coverage::lock_for_route(&mut tx, route.properties.workspace_id).await?;

        // Moved or deleted since the caller read it.
        Self::hold_in_workspace(&mut tx, route.id, route.properties.workspace_id).await?;

        let policy_json = serde_json::to_string(&route.policy).unwrap_or_default();

        // Not the status: only safety checks and system admins change it, and
        // the caller's may be older than their last change.
        sqlx::query(
            r#"
            UPDATE routes
            SET dest = $2, dest_format = $3, code = $4, ttl = $5,
                terminal = $6, policy_json = $7, updated_at = NOW()
            WHERE id = $1
            "#,
        )
        .bind(route.id)
        .bind(&route.dest)
        .bind(format!("{:?}", route.dest_format))
        .bind(route.code.map(|c| c as i32))
        .bind(route.ttl.map(|t| t as i64))
        .bind(format!("{:?}", route.terminal))
        .bind(&policy_json)
        .execute(&mut *tx)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;

        // Update properties
        let scripts_json = serde_json::to_string(&route.properties.scripts).unwrap_or_else(|_| "[]".to_string());
        let tags_json = serde_json::to_string(&route.properties.tags).unwrap_or_else(|_| "[]".to_string());
        let custom_json = serde_json::to_string(&route.properties.custom).unwrap_or_else(|_| "{}".to_string());
        let native_json = serde_json::to_string(&route.properties.native).unwrap_or_else(|_| "{}".to_string());
        let bundling_json = serde_json::to_string(&route.properties.bundling).unwrap_or_else(|_| "{}".to_string());
        let qr_settings_json = serde_json::to_string(&route.properties.qr_settings).unwrap_or_else(|_| "null".to_string());

        sqlx::query(
            r#"
            UPDATE route_properties
            SET scripts_json = $2, tags_json = $3, custom_json = $4,
                native_json = $5, bundling_json = $6, qr_settings_json = $7,
                opengraph = $8, allow_debug = $9, conversion_opt_out = $10,
                og_title = $11, og_description = $12, og_image_url = $13
            WHERE route_id = $1
            "#,
        )
        .bind(route.id)
        .bind(&scripts_json)
        .bind(&tags_json)
        .bind(&custom_json)
        .bind(&native_json)
        .bind(&bundling_json)
        .bind(&qr_settings_json)
        .bind(route.properties.opengraph)
        .bind(route.properties.allow_debug)
        .bind(route.properties.conversion_opt_out)
        .bind(&route.properties.og_title)
        .bind(&route.properties.og_description)
        .bind(&route.properties.og_image_url)
        .execute(&mut *tx)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;
        route_coverage::refresh_route(&mut tx, route.id).await?;

        tx.commit().await.map_err(|e| ApiError::internal(e.to_string()))?;

        self.get_by_id(route.id)
            .await?
            .ok_or_else(|| ApiError::internal("Failed to retrieve updated route"))
    }

    async fn move_to(&self, id: Uuid, from: Uuid, to: Uuid) -> Result<Route> {
        let db_err = |e: sqlx::Error| ApiError::internal(e.to_string());
        let mut tx = self.pool.begin().await.map_err(db_err)?;
        // In a fixed order, so that moves in opposite directions don't wait
        // for each other.
        for workspace in [from.min(to), from.max(to)] {
            route_coverage::lock_for_route(&mut tx, workspace).await?;
        }
        let (switch, status) = Self::hold_in_workspace(&mut tx, id, from).await?;

        sqlx::query("UPDATE route_properties SET workspace_id = $2 WHERE route_id = $1")
            .bind(id)
            .bind(to)
            .execute(&mut *tx)
            .await
            .map_err(insert_error)?;
        sqlx::query("UPDATE routes SET updated_at = NOW() WHERE id = $1").bind(id).execute(&mut *tx).await.map_err(db_err)?;

        // A conversion only lists routes of its own workspace. The router has
        // the list too, so it gets the shorter one.
        let shortened: Vec<(Uuid, String)> = sqlx::query_as(
            "WITH gone AS ( \
                 DELETE FROM conversion_routes cr USING conversions c \
                 WHERE cr.route_id = $1 AND c.id = cr.conversion_id AND c.workspace_id = $2 RETURNING c.id) \
             UPDATE conversions c SET version = version + 1, updated_at = NOW() FROM gone \
             WHERE c.id = gone.id RETURNING c.id, c.public_key",
        )
        .bind(id)
        .bind(from)
        .fetch_all(&mut *tx)
        .await
        .map_err(db_err)?;
        for (conversion, public_key) in shortened {
            queue_propagation(&mut tx, from, conversion, &public_key).await?;
        }
        route_coverage::refresh_route(&mut tx, id).await?;

        if switch == "main" {
            let is_active = status == "Active";
            // In the same order as the locks: these rows are locked too.
            let mut changes = [(from, -1), (to, 1)];
            changes.sort();
            for (workspace, delta) in changes {
                Self::adjust_workspace_route_stats(&mut tx, workspace, delta, is_active).await?;
            }
        }
        tx.commit().await.map_err(db_err)?;

        self.get_by_id(id).await?.ok_or_else(|| ApiError::internal("Failed to retrieve moved route"))
    }

    async fn delete(&self, id: Uuid) -> Result<()> {
        let mut tx = self.pool.begin().await.map_err(|e| ApiError::internal(e.to_string()))?;

        let existing = sqlx::query(
            "SELECT r.switch, r.status, r.domain_id, p.workspace_id, \
                COALESCE((SELECT uw.user_id FROM user_workspaces uw \
                          WHERE uw.workspace_id = p.workspace_id AND uw.role = 'Owner'), \
                         p.owner_id) AS plan_owner \
             FROM routes r \
             LEFT JOIN route_properties p ON p.route_id = r.id WHERE r.id = $1 FOR UPDATE OF r",
        )
        .bind(id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;

        // Delete properties first (foreign key)
        sqlx::query("DELETE FROM route_properties WHERE route_id = $1")
            .bind(id)
            .execute(&mut *tx)
            .await
            .map_err(|e| ApiError::internal(e.to_string()))?;

        sqlx::query("DELETE FROM routes WHERE id = $1")
            .bind(id)
            .execute(&mut *tx)
            .await
            .map_err(|e| ApiError::internal(e.to_string()))?;

        if let Some(existing) = existing {
            let switch: String = existing.try_get("switch").unwrap_or_default();
            if switch == "main" {
                let is_active: bool = existing
                    .try_get::<String, _>("status")
                    .map(|s| s == "Active")
                    .unwrap_or(true);
                let domain_id: Option<Uuid> = existing.try_get("domain_id").ok();
                let workspace_id: Option<Uuid> = existing.try_get("workspace_id").ok();

                if let Some(domain_id) = domain_id {
                    Self::adjust_domain_stats(&mut tx, domain_id, -1).await?;
                }
                if let Some(workspace_id) = workspace_id {
                    Self::adjust_workspace_route_stats(&mut tx, workspace_id, -1, is_active).await?;
                }

                // A freed place goes to the oldest plan-suspended route.
                let owner: Option<String> = existing.try_get("plan_owner").ok().flatten();
                if let Some(owner) = owner {
                    let (_, suspended): (i64, i64) = sqlx::query_as(AssertSqlSafe(plan_limits::route_usage_sql()))
                        .bind(&owner)
                        .fetch_one(&mut *tx)
                        .await
                        .map_err(|e| ApiError::internal(e.to_string()))?;
                    if suspended > 0 {
                        plan_repo::queue_message(&mut tx, &OutboxMessage::reconcile_entitlements(&owner)).await?;
                    }
                }
            }
        }

        tx.commit().await.map_err(|e| ApiError::internal(e.to_string()))?;

        Ok(())
    }

    async fn pending_coverage(&self, after: Uuid, limit: i64) -> Result<Vec<Uuid>> {
        sqlx::query_scalar(
            "SELECT route_id FROM route_properties \
             WHERE track_conversions <> track_conversions_sent AND route_id > $1 \
             ORDER BY route_id LIMIT $2",
        )
        .bind(after)
        .bind(limit)
        .fetch_all(&self.pool)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))
    }

    async fn mark_coverage_sent(&self, id: Uuid, sent: bool) -> Result<Option<bool>> {
        sqlx::query_scalar(
            "UPDATE route_properties SET track_conversions_sent = $2 WHERE route_id = $1 \
             RETURNING track_conversions",
        )
        .bind(id)
        .bind(sent)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))
    }

    async fn bulk_create(&self, routes: &[Route], route_limits: &BTreeMap<String, Option<u64>>) -> Result<Vec<Route>> {
        // All or nothing: one transaction, each owner checked once for the
        // whole batch. Owners are locked in a fixed order.
        let mut adding: BTreeMap<&str, u64> = BTreeMap::new();
        for route in routes.iter().filter(|r| r.switch == "main") {
            if let Some(owner) = route.properties.owner_id.as_deref() {
                *adding.entry(owner).or_default() += 1;
            }
        }
        let mut tx = self.pool.begin().await.map_err(|e| ApiError::internal(e.to_string()))?;
        for (owner, n) in adding {
            let limit = route_limits.get(owner).copied().flatten();
            plan_limits::guard_routes(&mut tx, owner, limit, n).await?;
        }
        for route in routes {
            Self::insert_in(&mut tx, route).await?;
        }
        tx.commit().await.map_err(|e| ApiError::internal(e.to_string()))?;

        let mut created = Vec::with_capacity(routes.len());
        for route in routes {
            created.push(
                self.get_by_id(route.id)
                    .await?
                    .ok_or_else(|| ApiError::internal("Failed to retrieve created route"))?,
            );
        }
        Ok(created)
    }

    async fn bulk_delete(&self, ids: &[Uuid]) -> Result<()> {
        for id in ids {
            self.delete(*id).await?;
        }
        Ok(())
    }

    async fn link_exists(&self, domain_id: Uuid, link: &str) -> Result<bool> {
        let row = sqlx::query(
            "SELECT EXISTS(SELECT 1 FROM routes WHERE domain_id = $1 AND link = $2 AND switch = 'main') as exists",
        )
        .bind(domain_id)
        .bind(link)
        .fetch_one(&self.pool)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;

        Ok(row.try_get::<bool, _>("exists").unwrap_or(false))
    }

    async fn find_existing_links(&self, domain_id: Uuid, links: &[String]) -> Result<Vec<String>> {
        if links.is_empty() {
            return Ok(Vec::new());
        }

        let rows = sqlx::query(
            r#"
            SELECT link FROM routes
            WHERE domain_id = $1 AND link = ANY($2) AND switch = 'main'
            "#,
        )
        .bind(domain_id)
        .bind(links)
        .fetch_all(&self.pool)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;

        Ok(rows
            .iter()
            .filter_map(|r| r.try_get::<String, _>("link").ok())
            .collect())
    }

    async fn count_by_domain(&self, domain_id: Uuid) -> Result<i64> {
        let row = sqlx::query(
            "SELECT COUNT(*) as count FROM routes WHERE domain_id = $1 AND switch = 'main'",
        )
        .bind(domain_id)
        .fetch_one(&self.pool)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;

        Ok(row.try_get::<i64, _>("count").unwrap_or(0))
    }

    async fn owned_route_ids(&self, owner_id: &str, after: Option<Uuid>, limit: i64) -> Result<Vec<Uuid>> {
        let sql = format!(
            "SELECT id FROM ({}) owned WHERE $2::uuid IS NULL OR id > $2 ORDER BY id LIMIT $3",
            plan_limits::owned_routes_of_one()
        );
        sqlx::query_scalar(AssertSqlSafe(sql))
            .bind(owner_id)
            .bind(after)
            .bind(limit)
            .fetch_all(&self.pool)
            .await
            .map_err(|e| ApiError::internal(e.to_string()))
    }

    async fn get_by_owner(&self, owner_id: &str, limit: i32) -> Result<Vec<Route>> {
        let rows = sqlx::query(
            r#"
            SELECT r.*,
                   p.id as properties_id, p.route_id as prop_route_id, p.domain_id as prop_domain_id,
                   p.owner_id, p.creator_id, p.workspace_id,
                   p.scripts_json, p.tags_json, p.custom_json, p.native_json,
                   p.bundling_json, p.qr_settings_json, p.opengraph, p.allow_debug, p.conversion_opt_out, p.track_conversions,
                   p.og_title, p.og_description, p.og_image_url,
                   EXISTS (SELECT 1 FROM users bu WHERE bu.blocked_at IS NOT NULL AND bu.id = COALESCE(
                       (SELECT uw.user_id FROM user_workspaces uw
                        WHERE uw.workspace_id = p.workspace_id AND uw.role = 'Owner' LIMIT 1),
                       p.owner_id)) AS owner_blocked
            FROM routes r
            LEFT JOIN route_properties p ON r.id = p.route_id
            WHERE p.owner_id = $1 AND r.switch = 'main'
            ORDER BY r.created_at DESC
            LIMIT $2
            "#,
        )
        .bind(owner_id)
        .bind(limit)
        .fetch_all(&self.pool)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;

        Ok(rows.iter().filter_map(|r| Self::map_row(r).ok()).collect())
    }

    async fn list_after(&self, after: Uuid, limit: i64) -> Result<Vec<Route>> {
        let rows = sqlx::query(
            r#"
            SELECT r.*,
                   p.id as properties_id, p.route_id as prop_route_id, p.domain_id as prop_domain_id,
                   p.owner_id, p.creator_id, p.workspace_id,
                   p.scripts_json, p.tags_json, p.custom_json, p.native_json,
                   p.bundling_json, p.qr_settings_json, p.opengraph, p.allow_debug, p.conversion_opt_out, p.track_conversions,
                   p.og_title, p.og_description, p.og_image_url,
                   EXISTS (SELECT 1 FROM users bu WHERE bu.blocked_at IS NOT NULL AND bu.id = COALESCE(
                       (SELECT uw.user_id FROM user_workspaces uw
                        WHERE uw.workspace_id = p.workspace_id AND uw.role = 'Owner' LIMIT 1),
                       p.owner_id)) AS owner_blocked
            FROM routes r
            LEFT JOIN route_properties p ON r.id = p.route_id
            WHERE r.id > $1
            ORDER BY r.id
            LIMIT $2
            "#,
        )
        .bind(after)
        .bind(limit)
        .fetch_all(&self.pool)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;

        Ok(rows.iter().filter_map(|r| Self::map_row(r).ok()).collect())
    }

    async fn count_by_workspace(&self, workspace_id: Uuid) -> Result<i64> {
        let row = sqlx::query(
            "SELECT COUNT(*) as count FROM routes r JOIN route_properties p ON r.id = p.route_id WHERE p.workspace_id = $1 AND r.switch = 'main'",
        )
        .bind(workspace_id)
        .fetch_one(&self.pool)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;

        Ok(row.try_get::<i64, _>("count").unwrap_or(0))
    }

    async fn list_blocked_by_workspace(&self, workspace_id: Uuid, limit: i32) -> Result<Vec<RouteInfo>> {
        let rows = sqlx::query(
            r#"
            SELECT r.id, r.link
            FROM routes r
            JOIN route_properties p ON p.route_id = r.id
            WHERE p.workspace_id = $1 AND r.status = 'Blocked' AND r.switch = 'main'
            ORDER BY r.updated_at DESC
            LIMIT $2
            "#,
        )
        .bind(workspace_id)
        .bind(limit)
        .fetch_all(&self.pool)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;

        Ok(rows
            .iter()
            .filter_map(|row| {
                let id: Uuid = row.try_get("id").ok()?;
                let link: String = row.try_get("link").ok()?;
                Some(RouteInfo { id, link, domain_name: None })
            })
            .collect())
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::domain::entities::{BlockedReason, ErrorCode};
    use crate::domain::traits::RouteSort;
    use crate::infrastructure::repositories::conversion_repo::tests::test_pool;
    use crate::infrastructure::repositories::plan_repo::tests::{insert_user, owned_workspace};

    pub(crate) fn route_for(owner: &str, workspace: Uuid, switch: &str) -> Route {
        Route {
            id: Uuid::new_v4(),
            switch: switch.into(),
            link: Uuid::new_v4().to_string(),
            properties: RouteProperties {
                owner_id: Some(owner.into()),
                workspace_id: workspace,
                ..Default::default()
            },
            ..Default::default()
        }
    }

    async fn count_routes(pool: &PgPool, workspace: Uuid) -> i64 {
        sqlx::query_scalar("SELECT COUNT(*) FROM route_properties WHERE workspace_id = $1")
            .bind(workspace)
            .fetch_one(pool)
            .await
            .unwrap()
    }

    /// Two workspaces of `owner`, with counters as the API creates them.
    async fn counted_workspaces(pool: &PgPool, owner: &str) -> (Uuid, Uuid) {
        let two = (owned_workspace(pool, owner, "User").await, owned_workspace(pool, owner, "User").await);
        sqlx::query("INSERT INTO workspace_stats (workspace_id) VALUES ($1), ($2)")
            .bind(two.0).bind(two.1).execute(pool).await.unwrap();
        two
    }

    async fn counters(pool: &PgPool, workspace: Uuid) -> (i64, i64, i64) {
        sqlx::query_as("SELECT route_count, active_route_count, blocked_route_count FROM workspace_stats WHERE workspace_id = $1")
            .bind(workspace).fetch_one(pool).await.unwrap()
    }

    #[tokio::test]
    #[ignore = "needs PostgreSQL"]
    async fn a_moved_route_leaves_its_workspace_and_counts_in_the_new_one() {
        let pool = test_pool().await;
        let repo = PgRouteRepository::new(pool.clone());
        let owner = insert_user(&pool).await;
        let (from, to) = counted_workspaces(&pool, &owner).await;
        let active = repo.create(&route_for(&owner, from, "main"), None).await.unwrap();
        let mut blocked = route_for(&owner, from, "main");
        blocked.status = RouteStatus::Blocked(BlockedReason::Unknown);
        let blocked = repo.create(&blocked, None).await.unwrap();
        assert_eq!((counters(&pool, from).await, counters(&pool, to).await), ((2, 1, 1), (0, 0, 0)));

        let moved = repo.move_to(blocked.id, from, to).await.unwrap();
        assert_eq!((moved.properties.workspace_id, &moved.link, &moved.status), (to, &blocked.link, &blocked.status));
        assert_eq!((counters(&pool, from).await, counters(&pool, to).await), ((1, 1, 0), (1, 0, 1)));

        // It isn't in the first workspace any more, neither to move nor to change.
        assert_eq!(repo.move_to(blocked.id, from, to).await.unwrap_err().code, ErrorCode::NotFound);
        let error = repo.update(&blocked).await.unwrap_err();
        assert_eq!(error.code, ErrorCode::NotFound, "read before the move, saved after it");
        let gone = repo.move_to(active.id, from, Uuid::new_v4()).await.unwrap_err();
        assert_eq!(gone.code, ErrorCode::Conflict, "the target no longer exists");
        assert_eq!(counters(&pool, from).await, (1, 1, 0));
    }

    #[tokio::test]
    #[ignore = "needs PostgreSQL"]
    async fn moves_in_opposite_directions_do_not_block_each_other() {
        let pool = test_pool().await;
        let repo = PgRouteRepository::new(pool.clone());
        let owner = insert_user(&pool).await;
        let (a, b) = counted_workspaces(&pool, &owner).await;
        let first = repo.create(&route_for(&owner, a, "main"), None).await.unwrap().id;
        let second = repo.create(&route_for(&owner, b, "main"), None).await.unwrap().id;
        for round in 0..20 {
            let (here, there) = if round % 2 == 0 { (a, b) } else { (b, a) };
            let (one, two) = tokio::join!(repo.move_to(first, here, there), repo.move_to(second, there, here));
            one.unwrap();
            two.unwrap();
        }
        assert_eq!((counters(&pool, a).await, counters(&pool, b).await), ((1, 1, 0), (1, 1, 0)));
    }

    /// Migration 20240122000000 on the former schema, where the workspace was
    /// optional text.
    #[tokio::test]
    #[ignore = "needs PostgreSQL"]
    async fn routes_without_a_workspace_get_the_owners_personal_one() {
        use crate::infrastructure::repositories::plan_repo::tests::pool_before;
        async fn old_route(pool: &PgPool, workspace: Option<String>, owner: &str) -> Uuid {
            let id = Uuid::new_v4();
            sqlx::query("INSERT INTO routes (id, switch, link) VALUES ($1, 'main', $2)")
                .bind(id).bind(id.to_string()).execute(pool).await.unwrap();
            sqlx::query("INSERT INTO route_properties (id, route_id, workspace_id, owner_id) VALUES ($1, $2, $3, $4)")
                .bind(Uuid::new_v4()).bind(id).bind(workspace).bind(owner).execute(pool).await.unwrap();
            id
        }
        async fn owner_with(pool: &PgPool, kinds: &[&str]) -> (String, Vec<Uuid>) {
            let owner = insert_user(pool).await;
            let mut workspaces = Vec::new();
            for kind in kinds {
                workspaces.push(owned_workspace(pool, &owner, kind).await);
            }
            (owner, workspaces)
        }

        let pool = pool_before(20240122000000).await;
        let (owner, workspaces) = owner_with(&pool, &["User", "System"]).await;
        let (team, personal) = (workspaces[0], workspaces[1]);
        let expected = [
            (old_route(&pool, Some(team.to_string().to_uppercase()), &owner).await, team),
            (old_route(&pool, None, &owner).await, personal),
            (old_route(&pool, Some(Uuid::new_v4().to_string()), &owner).await, personal),
        ];
        sqlx::migrate!("./migrations").run(&pool).await.unwrap();
        for (route, workspace) in expected {
            let stored: Uuid = sqlx::query_scalar("SELECT workspace_id FROM route_properties WHERE route_id = $1")
                .bind(route).fetch_one(&pool).await.unwrap();
            assert_eq!(stored, workspace);
        }

        // An Owner without a personal workspace: refused, and nothing changed.
        let pool = pool_before(20240122000000).await;
        let (owner, _) = owner_with(&pool, &["User"]).await;
        old_route(&pool, None, &owner).await;
        assert!(sqlx::migrate!("./migrations").run(&pool).await.is_err());
        let stored: Vec<Option<String>> = sqlx::query_scalar("SELECT workspace_id FROM route_properties").fetch_all(&pool).await.unwrap();
        assert_eq!(stored, [None], "still there, still text");
    }

    #[tokio::test]
    #[ignore = "needs PostgreSQL"]
    async fn block_reason_and_block_flags_are_read_back() {
        let pool = test_pool().await;
        let repo = PgRouteRepository::new(pool.clone());
        let owner = insert_user(&pool).await;
        let team = owned_workspace(&pool, &owner, "User").await;

        // A member's route in the owner's workspace counts as the owner's.
        let member = insert_user(&pool).await;
        let mut route = route_for(&member, team, "main");
        route.status = RouteStatus::Blocked(BlockedReason::Reasoned("MALWARE".into()));
        let saved = repo.create(&route, None).await.unwrap();
        assert_eq!(saved.status, route.status, "the threat type is kept");
        assert!(!saved.admin_blocked && !saved.owner_blocked);

        sqlx::query("UPDATE routes SET admin_blocked_at = NOW() WHERE id = $1").bind(saved.id).execute(&pool).await.unwrap();
        sqlx::query("UPDATE users SET blocked_at = NOW() WHERE id = $1").bind(&owner).execute(&pool).await.unwrap();
        let reloaded = repo.get_by_id(saved.id).await.unwrap().unwrap();
        assert!(reloaded.admin_blocked && reloaded.owner_blocked);

        // An update keeps the reason and leaves the admin block alone.
        let updated = repo.update(&Route { admin_blocked: false, ..reloaded }).await.unwrap();
        assert_eq!(updated.status, route.status);
        assert!(updated.admin_blocked);

        // Unblocking the member blocks nothing: only the workspace Owner counts.
        sqlx::query("UPDATE users SET blocked_at = NULL WHERE id = $1").bind(&owner).execute(&pool).await.unwrap();
        sqlx::query("UPDATE users SET blocked_at = NOW() WHERE id = $1").bind(&member).execute(&pool).await.unwrap();
        assert!(!repo.get_by_id(saved.id).await.unwrap().unwrap().owner_blocked);
    }

    #[tokio::test]
    #[ignore = "needs PostgreSQL"]
    async fn preview_fields_are_saved_and_reloaded() {
        let pool = test_pool().await;
        let repo = PgRouteRepository::new(pool.clone());
        let owner = insert_user(&pool).await;
        let team = owned_workspace(&pool, &owner, "User").await;

        let mut route = route_for(&owner, team, "main");
        route.properties.opengraph = true;
        route.properties.og_title = Some("Spring sale".into());
        route.properties.og_description = Some("Everything 20% off".into());
        route.properties.og_image_url = Some("https://cdn.example.com/card.png".into());
        repo.create(&route, None).await.unwrap();

        let loaded = repo.get_by_id(route.id).await.unwrap().unwrap();
        assert!(loaded.properties.opengraph);
        assert_eq!(loaded.properties.og_title.as_deref(), Some("Spring sale"));
        assert_eq!(loaded.properties.og_description.as_deref(), Some("Everything 20% off"));
        assert_eq!(loaded.properties.og_image_url.as_deref(), Some("https://cdn.example.com/card.png"));

        let mut changed = loaded.clone();
        changed.properties.og_title = Some("Summer sale".into());
        changed.properties.og_description = None;
        repo.update(&changed).await.unwrap();
        let reloaded = repo.get_by_id(route.id).await.unwrap().unwrap();
        assert_eq!(reloaded.properties.og_title.as_deref(), Some("Summer sale"));
        assert_eq!(reloaded.properties.og_description, None);
        assert_eq!(reloaded.properties.og_image_url.as_deref(), Some("https://cdn.example.com/card.png"));
    }

    #[tokio::test]
    #[ignore = "needs PostgreSQL"]
    async fn create_is_refused_at_the_owners_limit_across_workspaces() {
        let pool = test_pool().await;
        let repo = PgRouteRepository::new(pool.clone());
        let owner = insert_user(&pool).await;
        let personal = owned_workspace(&pool, &owner, "System").await;
        let team = owned_workspace(&pool, &owner, "User").await;

        repo.create(&route_for(&owner, personal, "main"), Some(2)).await.unwrap();
        repo.create(&route_for(&owner, team, "main"), Some(2)).await.unwrap();

        let err = repo.create(&route_for(&owner, team, "main"), Some(2)).await.unwrap_err();
        assert_eq!(err.code, ErrorCode::UpgradeRequired);
        let denial = err.entitlement.unwrap();
        assert_eq!((denial.key.as_str(), denial.value.clone(), denial.usage), ("routes", serde_json::json!(2), Some(2)));
        assert_eq!(count_routes(&pool, team).await, 1);

        // Unlimited, and variants, are never refused.
        repo.create(&route_for(&owner, team, "main"), None).await.unwrap();
        repo.create(&route_for(&owner, team, "b"), Some(2)).await.unwrap();
    }

    #[tokio::test]
    #[ignore = "needs PostgreSQL"]
    async fn bulk_create_over_the_limit_creates_nothing() {
        let pool = test_pool().await;
        let repo = PgRouteRepository::new(pool.clone());
        let owner = insert_user(&pool).await;
        let team = owned_workspace(&pool, &owner, "User").await;
        for _ in 0..3 {
            repo.create(&route_for(&owner, team, "main"), None).await.unwrap();
        }

        let batch: Vec<Route> = (0..3).map(|_| route_for(&owner, team, "main")).collect();
        let limits = BTreeMap::from([(owner.clone(), Some(5))]);
        let err = repo.bulk_create(&batch, &limits).await.unwrap_err();
        assert_eq!(err.code, ErrorCode::UpgradeRequired);
        assert_eq!(count_routes(&pool, team).await, 3);

        let fits: Vec<Route> = (0..2).map(|_| route_for(&owner, team, "main")).collect();
        assert_eq!(repo.bulk_create(&fits, &limits).await.unwrap().len(), 2);
        assert_eq!(count_routes(&pool, team).await, 5);
    }

    #[tokio::test]
    #[ignore = "needs PostgreSQL"]
    async fn bulk_create_with_a_failing_row_creates_nothing() {
        let pool = test_pool().await;
        let repo = PgRouteRepository::new(pool.clone());
        let owner = insert_user(&pool).await;
        let team = owned_workspace(&pool, &owner, "User").await;

        let first = route_for(&owner, team, "main");
        let mut duplicate = route_for(&owner, team, "main");
        duplicate.id = first.id; // primary key clash on the second insert
        let err = repo.bulk_create(&[first, duplicate], &BTreeMap::new()).await;
        assert!(err.is_err());
        assert_eq!(count_routes(&pool, team).await, 0);
    }

    #[tokio::test]
    #[ignore = "needs PostgreSQL"]
    async fn update_keeps_plan_suspension_and_order() {
        let pool = test_pool().await;
        let repo = PgRouteRepository::new(pool.clone());
        let owner = insert_user(&pool).await;
        let team = owned_workspace(&pool, &owner, "User").await;
        let mut route = repo.create(&route_for(&owner, team, "main"), None).await.unwrap();
        sqlx::query("UPDATE routes SET suspended_by_plan = TRUE, plan_order = '2001-01-01' WHERE id = $1")
            .bind(route.id).execute(&pool).await.unwrap();

        route.dest = Some("https://example.test/new".into());
        route.suspended_by_plan = false; // whatever the caller sends
        repo.update(&route).await.unwrap();

        let stored = repo.get_by_id(route.id).await.unwrap().unwrap();
        assert!(stored.suspended_by_plan);
        assert_eq!(stored.dest.as_deref(), Some("https://example.test/new"));
        let order: chrono::DateTime<chrono::Utc> = sqlx::query_scalar("SELECT plan_order FROM routes WHERE id = $1")
            .bind(route.id).fetch_one(&pool).await.unwrap();
        assert_eq!(order.format("%Y").to_string(), "2001");
    }

    fn in_workspace(workspace: Uuid, sort: RouteSort) -> RouteFilters {
        RouteFilters { workspace_id: Some(workspace), sort, ..Default::default() }
    }

    #[tokio::test]
    #[ignore = "needs PostgreSQL"]
    async fn list_sorts_by_link_across_pages() {
        let pool = test_pool().await;
        let repo = PgRouteRepository::new(pool.clone());
        let owner = insert_user(&pool).await;
        let team = owned_workspace(&pool, &owner, "User").await;
        for link in ["gamma", "Beta", "alpha", "delta"] {
            let mut route = route_for(&owner, team, "main");
            route.link = format!("{link}-{}", Uuid::new_v4());
            repo.create(&route, None).await.unwrap();
        }

        let first = repo.list(1, 2, in_workspace(team, RouteSort::LinkAsc)).await.unwrap();
        let second = repo.list(2, 2, in_workspace(team, RouteSort::LinkAsc)).await.unwrap();
        let links: Vec<String> = first.items.iter().chain(&second.items)
            .map(|r| r.link.split('-').next().unwrap().to_lowercase()).collect();
        assert_eq!(links, ["alpha", "beta", "delta", "gamma"], "case is ignored");
        assert_eq!(first.total_count, 4);
    }

    #[tokio::test]
    #[ignore = "needs PostgreSQL"]
    async fn list_pages_are_stable_when_creation_times_are_equal() {
        let pool = test_pool().await;
        let repo = PgRouteRepository::new(pool.clone());
        let owner = insert_user(&pool).await;
        let team = owned_workspace(&pool, &owner, "User").await;
        let mut created = Vec::new();
        for _ in 0..6 {
            created.push(repo.create(&route_for(&owner, team, "main"), None).await.unwrap().id);
        }
        sqlx::query("UPDATE routes SET created_at = '2001-01-01' WHERE id = ANY($1)")
            .bind(&created).execute(&pool).await.unwrap();

        for sort in [RouteSort::CreatedDesc, RouteSort::CreatedAsc] {
            let mut seen = Vec::new();
            for page in 1..=3 {
                seen.extend(repo.list(page, 2, in_workspace(team, sort)).await.unwrap().items.iter().map(|r| r.id));
            }
            let mut unique = seen.clone();
            unique.sort();
            unique.dedup();
            assert_eq!(unique.len(), 6, "{sort:?}: pages overlap or skip a route");
        }
    }

    #[tokio::test]
    #[ignore = "needs PostgreSQL"]
    async fn list_newest_first_by_default() {
        let pool = test_pool().await;
        let repo = PgRouteRepository::new(pool.clone());
        let owner = insert_user(&pool).await;
        let team = owned_workspace(&pool, &owner, "User").await;
        let old = repo.create(&route_for(&owner, team, "main"), None).await.unwrap().id;
        let new = repo.create(&route_for(&owner, team, "main"), None).await.unwrap().id;
        sqlx::query("UPDATE routes SET created_at = '2001-01-01' WHERE id = $1").bind(old).execute(&pool).await.unwrap();

        let ids: Vec<Uuid> = repo.list(1, 10, in_workspace(team, RouteSort::default())).await.unwrap()
            .items.iter().map(|r| r.id).collect();
        assert_eq!(ids, [new, old]);
    }

    #[tokio::test]
    #[ignore = "needs PostgreSQL"]
    async fn blocked_status_filter_matches_every_blocking_reason() {
        let pool = test_pool().await;
        let repo = PgRouteRepository::new(pool.clone());
        let owner = insert_user(&pool).await;
        let team = owned_workspace(&pool, &owner, "User").await;
        let mut expected = Vec::new();
        for reason in [BlockedReason::Unknown, BlockedReason::Reasoned("phishing".into())] {
            let mut route = route_for(&owner, team, "main");
            route.status = RouteStatus::Blocked(reason);
            expected.push(repo.create(&route, None).await.unwrap().id);
        }
        repo.create(&route_for(&owner, team, "main"), None).await.unwrap(); // active

        let filters = RouteFilters { status: Some("Blocked".into()), ..in_workspace(team, RouteSort::default()) };
        let mut ids: Vec<Uuid> = repo.list(1, 10, filters).await.unwrap().items.iter().map(|r| r.id).collect();
        ids.sort();
        expected.sort();
        assert_eq!(ids, expected);
    }

    async fn reconciles_queued(pool: &PgPool, owner: &str) -> i64 {
        sqlx::query_scalar(
            "SELECT COUNT(*) FROM outbox_messages WHERE message_type = 'ReconcileEntitlements' AND payload LIKE $1",
        )
        .bind(format!("%{owner}%"))
        .fetch_one(pool)
        .await
        .unwrap()
    }

    #[tokio::test]
    #[ignore = "needs PostgreSQL"]
    async fn deleting_a_route_reconciles_only_when_routes_are_suspended() {
        let pool = test_pool().await;
        let repo = PgRouteRepository::new(pool.clone());
        let owner = insert_user(&pool).await;
        let team = owned_workspace(&pool, &owner, "User").await;
        let mut ids = Vec::new();
        for _ in 0..3 {
            ids.push(repo.create(&route_for(&owner, team, "main"), None).await.unwrap().id);
        }

        repo.delete(ids[0]).await.unwrap();
        assert_eq!(reconciles_queued(&pool, &owner).await, 0, "nothing is waiting for a place");

        sqlx::query("UPDATE routes SET suspended_by_plan = TRUE WHERE id = $1").bind(ids[2]).execute(&pool).await.unwrap();
        repo.bulk_delete(&[ids[1]]).await.unwrap();
        assert_eq!(reconciles_queued(&pool, &owner).await, 1);
    }

    #[tokio::test]
    #[ignore = "needs PostgreSQL"]
    async fn after_a_delete_reconcile_restores_the_oldest_suspended_route() {
        use crate::domain::entities::{EntitlementKey, EntitlementValue, Entitlements};
        use crate::domain::traits::PlanRepository;

        let pool = test_pool().await;
        let repo = PgRouteRepository::new(pool.clone());
        let plans = plan_repo::PgPlanRepository::new(pool.clone());
        let owner = insert_user(&pool).await;
        let team = owned_workspace(&pool, &owner, "User").await;
        let mut ids = Vec::new();
        for _ in 0..4 {
            ids.push(repo.create(&route_for(&owner, team, "main"), None).await.unwrap().id);
        }
        for (i, id) in ids.iter().enumerate() {
            sqlx::query("UPDATE routes SET plan_order = NOW() - make_interval(days => $2) WHERE id = $1")
                .bind(id).bind(10 - i as i32).execute(&pool).await.unwrap();
        }
        let limit = Entitlements::resolve(
            "t",
            &BTreeMap::from([(EntitlementKey::Routes, EntitlementValue::Limit(Some(2)))]),
            &BTreeMap::new(),
        );
        plans.apply_suspensions(&owner, &limit).await.unwrap();

        repo.delete(ids[0]).await.unwrap();
        let changes = plans.apply_suspensions(&owner, &limit).await.unwrap();
        assert_eq!(changes.routes, vec![ids[2]], "the oldest suspended route takes the place");
        assert!(repo.get_by_id(ids[3]).await.unwrap().unwrap().suspended_by_plan);
    }
}
