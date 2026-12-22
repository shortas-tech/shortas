//! Cross-tenant reads and writes for system admins.

use async_trait::async_trait;
use serde_json::json;
use sqlx::{PgPool, Postgres, Row, Transaction};
use uuid::Uuid;

use super::{admin_query, audit_log};
use super::plan_repo::queue_message;
use crate::domain::entities::{actions, Actor, ApiError, AuditEntry, AuditTarget, ErrorCode, OutboxMessage, Result};
use crate::domain::traits::{
    AdminRepository, AdminRoute, AdminUser, AdminUserDetail, AuditFilters, Overview, Page, RouteFiltersAdmin, UserFilters,
};

/// PostgreSQL admin repository.
pub struct PgAdminRepository {
    pool: PgPool,
}

impl PgAdminRepository {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

fn db_err(e: sqlx::Error) -> ApiError {
    ApiError::internal(e.to_string())
}

/// A main route's block state, locked for the rest of the transaction.
struct RouteBlock {
    status: String,
    status_reason: Option<String>,
    admin_block_reason: Option<String>,
    admin_blocked: bool,
    workspace_id: Option<Uuid>,
}

impl RouteBlock {
    async fn lock(tx: &mut Transaction<'_, Postgres>, route_id: Uuid) -> Result<Self> {
        let row = sqlx::query(
            "SELECT r.status, r.status_reason, r.admin_block_reason, r.admin_blocked_at IS NOT NULL AS admin_blocked, \
                    p.workspace_id \
             FROM routes r LEFT JOIN route_properties p ON p.route_id = r.id \
             WHERE r.id = $1 AND r.switch = 'main' FOR UPDATE OF r",
        )
        .bind(route_id)
        .fetch_optional(&mut **tx)
        .await
        .map_err(db_err)?
        .ok_or_else(|| ApiError::not_found("Route", &route_id.to_string()))?;
        Ok(Self {
            status: row.try_get("status").map_err(db_err)?,
            status_reason: row.try_get("status_reason").map_err(db_err)?,
            admin_block_reason: row.try_get("admin_block_reason").map_err(db_err)?,
            admin_blocked: row.try_get("admin_blocked").map_err(db_err)?,
            workspace_id: row
                .try_get::<Option<String>, _>("workspace_id")
                .map_err(db_err)?
                .and_then(|w| Uuid::parse_str(&w).ok()),
        })
    }

    /// As the audit log records it. The admin's reason is private to admins.
    fn json(&self) -> serde_json::Value {
        json!({
            "adminBlocked": self.admin_blocked,
            "adminBlockReason": self.admin_block_reason,
            "status": self.status,
            "statusReason": self.status_reason,
        })
    }
}

fn reason(by: &Actor) -> Result<&str> {
    by.reason.as_deref().ok_or_else(|| ApiError::validation("A reason is required"))
}

/// Record the change, queue the route for the router, and commit.
async fn finish(
    mut tx: Transaction<'_, Postgres>,
    route_id: Uuid,
    by: &Actor,
    action: &str,
    before: &RouteBlock,
) -> Result<()> {
    let after = RouteBlock::lock(&mut tx, route_id).await?;
    let entry = AuditEntry::new(
        by,
        action,
        AuditTarget::Route,
        &route_id.to_string(),
        Some(before.json()),
        Some(after.json()),
    );
    audit_log::record(&mut tx, &entry).await?;
    queue_message(&mut tx, &OutboxMessage::sync_route(route_id)).await?;
    tx.commit().await.map_err(db_err)
}

/// A user's block state, locked for the rest of the transaction.
struct UserBlock {
    blocked: bool,
    reason: Option<String>,
    is_admin: bool,
}

impl UserBlock {
    async fn lock(tx: &mut Transaction<'_, Postgres>, user_id: &str) -> Result<Self> {
        let row = sqlx::query(
            "SELECT blocked_at IS NOT NULL AS blocked, blocked_reason, is_admin FROM users WHERE id = $1 FOR UPDATE",
        )
        .bind(user_id)
        .fetch_optional(&mut **tx)
        .await
        .map_err(db_err)?
        .ok_or_else(|| ApiError::not_found("User", user_id))?;
        Ok(Self {
            blocked: row.try_get("blocked").map_err(db_err)?,
            reason: row.try_get("blocked_reason").map_err(db_err)?,
            is_admin: row.try_get("is_admin").map_err(db_err)?,
        })
    }

    fn json(&self) -> serde_json::Value {
        json!({ "blocked": self.blocked, "blockedReason": self.reason })
    }
}

impl PgAdminRepository {
    /// Set (`Some(reason)`) or clear (`None`) a user's block, with its audit
    /// entry and the reconcile of their routes, in one transaction.
    async fn set_user_block(&self, user_id: &str, by: &Actor, block: Option<&str>, action: &str) -> Result<()> {
        let mut tx = self.pool.begin().await.map_err(db_err)?;
        let before = UserBlock::lock(&mut tx, user_id).await?;
        if block.is_some() {
            if user_id == by.id {
                return Err(ApiError::new(ErrorCode::Forbidden, "You cannot block yourself"));
            }
            if before.is_admin {
                return Err(ApiError::new(ErrorCode::Forbidden, "System administrators cannot be blocked"));
            }
        }
        sqlx::query(
            "UPDATE users SET blocked_at = CASE WHEN $2::text IS NULL THEN NULL ELSE NOW() END, \
                    blocked_reason = $2, blocked_by = CASE WHEN $2::text IS NULL THEN NULL ELSE $3 END, \
                    updated_at = NOW() \
             WHERE id = $1",
        )
        .bind(user_id)
        .bind(block)
        .bind(&by.id)
        .execute(&mut *tx)
        .await
        .map_err(db_err)?;
        let after = UserBlock::lock(&mut tx, user_id).await?;
        let entry =
            AuditEntry::new(by, action, AuditTarget::User, user_id, Some(before.json()), Some(after.json()));
        audit_log::record(&mut tx, &entry).await?;
        queue_message(&mut tx, &OutboxMessage::reconcile_owner_block(user_id)).await?;
        tx.commit().await.map_err(db_err)
    }
}

#[async_trait]
impl AdminRepository for PgAdminRepository {
    async fn block_user(&self, user_id: &str, by: &Actor) -> Result<()> {
        let reason = reason(by)?;
        self.set_user_block(user_id, by, Some(reason), actions::USER_BLOCK).await
    }

    async fn unblock_user(&self, user_id: &str, by: &Actor) -> Result<()> {
        reason(by)?;
        self.set_user_block(user_id, by, None, actions::USER_UNBLOCK).await
    }

    async fn audit(&self, filters: AuditFilters) -> Result<Page<AuditEntry>> {
        audit_log::list(&self.pool, &filters).await
    }

    async fn overview(&self) -> Result<Overview> {
        admin_query::overview(&self.pool).await
    }

    async fn users(&self, filters: UserFilters) -> Result<Page<AdminUser>> {
        admin_query::users(&self.pool, &filters).await
    }

    async fn user(&self, user_id: &str) -> Result<Option<AdminUserDetail>> {
        admin_query::user(&self.pool, user_id).await
    }

    async fn routes(&self, filters: RouteFiltersAdmin) -> Result<Page<AdminRoute>> {
        admin_query::routes(&self.pool, &filters).await
    }

    async fn route(&self, route_id: Uuid) -> Result<Option<AdminRoute>> {
        admin_query::route(&self.pool, route_id).await
    }

    async fn block_route(&self, route_id: Uuid, by: &Actor) -> Result<()> {
        let reason = reason(by)?;
        let mut tx = self.pool.begin().await.map_err(db_err)?;
        let before = RouteBlock::lock(&mut tx, route_id).await?;
        sqlx::query(
            "UPDATE routes SET admin_blocked_at = NOW(), admin_block_reason = $2, admin_blocked_by = $3, \
                    updated_at = NOW() \
             WHERE id = $1",
        )
        .bind(route_id)
        .bind(reason)
        .bind(&by.id)
        .execute(&mut *tx)
        .await
        .map_err(db_err)?;
        finish(tx, route_id, by, actions::ROUTE_BLOCK, &before).await
    }

    async fn unblock_route(&self, route_id: Uuid, by: &Actor) -> Result<()> {
        reason(by)?;
        let mut tx = self.pool.begin().await.map_err(db_err)?;
        let before = RouteBlock::lock(&mut tx, route_id).await?;
        // Also lifts a safety block: the next regular check blocks the route
        // again if its destination is still unsafe.
        sqlx::query(
            "UPDATE routes SET admin_blocked_at = NULL, admin_block_reason = NULL, admin_blocked_by = NULL, \
                    status = 'Active', status_reason = NULL, updated_at = NOW() \
             WHERE id = $1",
        )
        .bind(route_id)
        .execute(&mut *tx)
        .await
        .map_err(db_err)?;
        // Workspace stats count the stored status, which only changes here
        // when a safety block is lifted.
        if before.status != "Active" {
            if let Some(workspace_id) = before.workspace_id {
                sqlx::query(
                    "UPDATE workspace_stats \
                     SET active_route_count = active_route_count + 1, \
                         blocked_route_count = GREATEST(blocked_route_count - 1, 0), updated_at = NOW() \
                     WHERE workspace_id = $1",
                )
                .bind(workspace_id)
                .execute(&mut *tx)
                .await
                .map_err(db_err)?;
            }
        }
        finish(tx, route_id, by, actions::ROUTE_UNBLOCK, &before).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::entities::{actions, Actor, AuditTarget};
    use crate::domain::traits::{Cursor, DomainFilter, EffectiveStatus};
    use crate::infrastructure::repositories::conversion_repo::tests::test_pool;
    use chrono::{Duration, Utc};
    use uuid::Uuid;

    use crate::domain::entities::{BlockedReason, Route, RouteStatus};
    use crate::domain::traits::RouteRepository;
    use crate::infrastructure::repositories::plan_repo::tests::{audit_of, insert_user, owned_workspace};
    use crate::infrastructure::repositories::route_repo::tests::route_for;
    use crate::infrastructure::repositories::PgRouteRepository;

    fn admin(reason: &str) -> Actor {
        Actor::new("admin-1", Some("admin@example.com".into())).with_reason(reason).unwrap()
    }

    /// A main route in a workspace with a stats row, saved with `status`.
    async fn saved_route(pool: &PgPool, status: RouteStatus) -> (Route, Uuid) {
        let owner = insert_user(pool).await;
        let workspace = owned_workspace(pool, &owner, "User").await;
        sqlx::query(
            "INSERT INTO workspace_stats (workspace_id, route_count, active_route_count, blocked_route_count, member_count, updated_at) \
             VALUES ($1, 0, 0, 0, 1, NOW())",
        )
        .bind(workspace)
        .execute(pool)
        .await
        .unwrap();
        let route = Route { status, ..route_for(&owner, workspace, "main") };
        (PgRouteRepository::new(pool.clone()).create(&route, None).await.unwrap(), workspace)
    }

    async fn stats(pool: &PgPool, workspace: Uuid) -> (i32, i32) {
        let row = sqlx::query("SELECT active_route_count, blocked_route_count FROM workspace_stats WHERE workspace_id = $1")
            .bind(workspace)
            .fetch_one(pool)
            .await
            .unwrap();
        (row.get::<i64, _>(0) as i32, row.get::<i64, _>(1) as i32)
    }

    async fn queued_syncs(pool: &PgPool, route: Uuid) -> i64 {
        sqlx::query_scalar("SELECT COUNT(*) FROM outbox_messages WHERE message_type = 'SyncRoute' AND payload LIKE $1")
            .bind(format!("%{route}%"))
            .fetch_one(pool)
            .await
            .unwrap()
    }

    #[tokio::test]
    #[ignore = "needs PostgreSQL"]
    async fn block_keeps_the_status_and_unblock_lifts_both_blocks() {
        let pool = test_pool().await;
        let repo = PgAdminRepository::new(pool.clone());
        let routes = PgRouteRepository::new(pool.clone());
        let malware = RouteStatus::Blocked(BlockedReason::Reasoned("MALWARE".into()));
        let (route, workspace) = saved_route(&pool, malware.clone()).await;
        assert_eq!(stats(&pool, workspace).await, (0, 1));

        repo.block_route(route.id, &admin("phishing report")).await.unwrap();
        let blocked = routes.get_by_id(route.id).await.unwrap().unwrap();
        assert!(blocked.admin_blocked);
        assert_eq!(blocked.status, malware, "the safety block is kept apart");
        let by: Option<String> = sqlx::query_scalar("SELECT admin_blocked_by FROM routes WHERE id = $1")
            .bind(route.id)
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(by.as_deref(), Some("admin-1"));
        assert_eq!(queued_syncs(&pool, route.id).await, 1, "queued for the router with the change");

        repo.unblock_route(route.id, &admin("false positive")).await.unwrap();
        let unblocked = routes.get_by_id(route.id).await.unwrap().unwrap();
        assert!(!unblocked.admin_blocked);
        assert_eq!(unblocked.status, RouteStatus::Active, "the safety block is lifted too");
        assert_eq!(stats(&pool, workspace).await, (1, 0));
        assert_eq!(queued_syncs(&pool, route.id).await, 2);

        let entries = audit_of(&pool, &route.id.to_string()).await;
        assert_eq!(entries.iter().map(|e| e.action.as_str()).collect::<Vec<_>>(), [actions::ROUTE_BLOCK, actions::ROUTE_UNBLOCK]);
        assert_eq!(entries[0].actor_id, "admin-1");
        assert_eq!(entries[0].actor_email.as_deref(), Some("admin@example.com"));
        assert_eq!(entries[0].reason.as_deref(), Some("phishing report"));
        assert_eq!(entries[0].before.as_ref().unwrap()["adminBlocked"], false);
        assert_eq!(entries[0].after.as_ref().unwrap()["adminBlocked"], true);
        assert_eq!(entries[0].after.as_ref().unwrap()["adminBlockReason"], "phishing report");
        assert_eq!(entries[1].before.as_ref().unwrap()["status"], "Blocked");
        assert_eq!(entries[1].after.as_ref().unwrap()["status"], "Active");
        assert_eq!(entries[1].reason.as_deref(), Some("false positive"));
    }

    #[tokio::test]
    #[ignore = "needs PostgreSQL"]
    async fn unblocking_an_active_route_leaves_the_stats_alone() {
        let pool = test_pool().await;
        let repo = PgAdminRepository::new(pool.clone());
        let (route, workspace) = saved_route(&pool, RouteStatus::Active).await;
        repo.block_route(route.id, &admin("spam")).await.unwrap();
        repo.unblock_route(route.id, &admin("reviewed")).await.unwrap();
        assert_eq!(stats(&pool, workspace).await, (1, 0));
    }

    #[tokio::test]
    #[ignore = "needs PostgreSQL"]
    async fn variants_unknown_routes_and_missing_reasons_change_nothing() {
        let pool = test_pool().await;
        let repo = PgAdminRepository::new(pool.clone());
        let (route, _) = saved_route(&pool, RouteStatus::Active).await;
        let variant = Route { id: Uuid::new_v4(), switch: "mobile".into(), ..route.clone() };
        PgRouteRepository::new(pool.clone()).create(&variant, None).await.unwrap();

        for id in [variant.id, Uuid::new_v4()] {
            let err = repo.block_route(id, &admin("spam")).await.unwrap_err();
            assert_eq!(err.status_code(), 404, "{id}");
        }
        let no_reason = Actor::new("admin-1", None);
        assert_eq!(repo.block_route(route.id, &no_reason).await.unwrap_err().status_code(), 400);
        assert_eq!(repo.unblock_route(route.id, &no_reason).await.unwrap_err().status_code(), 400);
        assert!(audit_of(&pool, &route.id.to_string()).await.is_empty());
        assert_eq!(queued_syncs(&pool, route.id).await, 0);
    }

    async fn queued_reconciles(pool: &PgPool, user: &str) -> i64 {
        sqlx::query_scalar("SELECT COUNT(*) FROM outbox_messages WHERE message_type = 'ReconcileOwnerBlock' AND payload LIKE $1")
            .bind(format!("%\"{user}\"%"))
            .fetch_one(pool)
            .await
            .unwrap()
    }

    /// The admin panel shows who blocked a user or route by email, not by id.
    #[tokio::test]
    #[ignore = "needs PostgreSQL"]
    async fn blocks_name_the_administrator_by_email() {
        let pool = test_pool().await;
        let repo = PgAdminRepository::new(pool.clone());
        let (route, _) = saved_route(&pool, RouteStatus::Active).await;
        let user = route.properties.owner_id.clone().unwrap();
        let admin_id = insert_user(&pool).await;
        let by = Actor::new(&admin_id, None).with_reason("phishing").unwrap();

        repo.block_route(route.id, &by).await.unwrap();
        repo.block_user(&user, &by).await.unwrap();
        let email = Some(format!("{admin_id}@example.test"));
        assert_eq!(repo.route(route.id).await.unwrap().unwrap().admin_blocked_by_email, email);
        let blocked = repo.user(&user).await.unwrap().unwrap();
        assert_eq!(blocked.user.blocked_by_email, email);
        assert_eq!(blocked.user.blocked_by.as_deref(), Some(admin_id.as_str()));

        // An administrator with no user record (yet) is named by id only.
        repo.unblock_user(&user, &by).await.unwrap();
        repo.block_user(&user, &admin("spam")).await.unwrap();
        assert_eq!(repo.user(&user).await.unwrap().unwrap().user.blocked_by_email, None);
    }

    /// Blocking the Owner of a workspace blocks its routes, a member's
    /// included; a workspace the user is only a member of is untouched.
    #[tokio::test]
    #[ignore = "needs PostgreSQL"]
    async fn blocking_a_user_blocks_the_routes_they_own_and_is_audited() {
        let pool = test_pool().await;
        let repo = PgAdminRepository::new(pool.clone());
        let routes = PgRouteRepository::new(pool.clone());
        let (owned, _) = saved_route(&pool, RouteStatus::Active).await;
        let user = owned.properties.owner_id.clone().unwrap();
        // A route "user" created in someone else's workspace.
        let boss = insert_user(&pool).await;
        let team = owned_workspace(&pool, &boss, "User").await;
        sqlx::query("INSERT INTO user_workspaces (id, user_id, workspace_id, role) VALUES ($1, $2, $3, 'Member')")
            .bind(Uuid::new_v4()).bind(&user).bind(team).execute(&pool).await.unwrap();
        let elsewhere = routes.create(&route_for(&user, team, "main"), None).await.unwrap();

        repo.block_user(&user, &admin("spam campaign")).await.unwrap();
        assert!(routes.get_by_id(owned.id).await.unwrap().unwrap().owner_blocked);
        assert!(!routes.get_by_id(elsewhere.id).await.unwrap().unwrap().owner_blocked, "not their workspace");
        let row = sqlx::query("SELECT blocked_at IS NOT NULL AS b, blocked_reason, blocked_by FROM users WHERE id = $1")
            .bind(&user).fetch_one(&pool).await.unwrap();
        assert!(row.get::<bool, _>("b"));
        assert_eq!(row.get::<Option<String>, _>("blocked_reason").as_deref(), Some("spam campaign"));
        assert_eq!(row.get::<Option<String>, _>("blocked_by").as_deref(), Some("admin-1"));
        assert_eq!(queued_reconciles(&pool, &user).await, 1);
        assert_eq!(routes.owned_route_ids(&user, None, 10).await.unwrap(), [owned.id], "what the reconcile re-sends");

        repo.unblock_user(&user, &admin("appeal accepted")).await.unwrap();
        assert!(!routes.get_by_id(owned.id).await.unwrap().unwrap().owner_blocked);
        let row = sqlx::query("SELECT blocked_at, blocked_reason, blocked_by FROM users WHERE id = $1")
            .bind(&user).fetch_one(&pool).await.unwrap();
        assert!(row.get::<Option<chrono::DateTime<Utc>>, _>("blocked_at").is_none());
        assert!(row.get::<Option<String>, _>("blocked_reason").is_none());
        assert_eq!(queued_reconciles(&pool, &user).await, 2);

        let entries = audit_of(&pool, &user).await;
        assert_eq!(entries.iter().map(|e| e.action.as_str()).collect::<Vec<_>>(), [actions::USER_BLOCK, actions::USER_UNBLOCK]);
        assert_eq!(entries[0].before.as_ref().unwrap()["blocked"], false);
        assert_eq!(entries[0].after.as_ref().unwrap()["blockedReason"], "spam campaign");
        assert_eq!(entries[1].after.as_ref().unwrap()["blocked"], false);
        assert_eq!(entries[1].reason.as_deref(), Some("appeal accepted"));
    }

    #[tokio::test]
    #[ignore = "needs PostgreSQL"]
    async fn admins_and_the_caller_cannot_be_blocked() {
        let pool = test_pool().await;
        let repo = PgAdminRepository::new(pool.clone());
        let other_admin = insert_user(&pool).await;
        sqlx::query("UPDATE users SET is_admin = TRUE WHERE id = $1").bind(&other_admin).execute(&pool).await.unwrap();
        let me = insert_user(&pool).await;
        let me_admin = Actor::new(me.as_str(), None).with_reason("oops").unwrap();

        for (user, by) in [(&other_admin, admin("rogue")), (&me, me_admin)] {
            let err = repo.block_user(user, &by).await.unwrap_err();
            assert_eq!(err.status_code(), 403, "{user}");
            let blocked: bool = sqlx::query_scalar("SELECT blocked_at IS NOT NULL FROM users WHERE id = $1")
                .bind(user).fetch_one(&pool).await.unwrap();
            assert!(!blocked, "nothing changes");
            assert!(audit_of(&pool, user).await.is_empty());
            assert_eq!(queued_reconciles(&pool, user).await, 0);
        }
        assert_eq!(repo.block_user("nobody-at-all", &admin("x")).await.unwrap_err().status_code(), 404);
    }

    /// A plan of its own, so its user count is this test's alone.
    async fn own_plan(pool: &PgPool) -> (Uuid, String) {
        let (id, key) = (Uuid::new_v4(), format!("t{}", &Uuid::new_v4().simple().to_string()[..12]));
        sqlx::query("INSERT INTO plans (id, key, name) VALUES ($1, $2, 'Test plan')")
            .bind(id).bind(&key).execute(pool).await.unwrap();
        (id, key)
    }

    async fn put_on(pool: &PgPool, user: &str, plan: Uuid) {
        sqlx::query("UPDATE users SET plan_id = $2 WHERE id = $1").bind(user).bind(plan).execute(pool).await.unwrap();
    }

    fn of_owner(owner: &str) -> RouteFiltersAdmin {
        RouteFiltersAdmin { owner_id: Some(owner.into()), limit: 50, ..Default::default() }
    }

    /// One route per status, plus one with several blocks: counted once, as
    /// the router serves it.
    #[tokio::test]
    #[ignore = "needs PostgreSQL"]
    async fn routes_are_listed_once_by_the_status_the_router_serves() {
        let pool = test_pool().await;
        let repo = PgAdminRepository::new(pool.clone());
        let routes = PgRouteRepository::new(pool.clone());
        let malware = RouteStatus::Blocked(BlockedReason::Reasoned("MALWARE".into()));
        let (active, workspace) = saved_route(&pool, RouteStatus::Active).await;
        let owner = active.properties.owner_id.clone().unwrap();
        let save = |status: RouteStatus| {
            let route = Route { status, ..route_for(&owner, workspace, "main") };
            let routes = &routes;
            async move { routes.create(&route, None).await.unwrap() }
        };
        let unsafe_route = save(malware.clone()).await;
        let over_plan = save(RouteStatus::Active).await;
        sqlx::query("UPDATE routes SET suspended_by_plan = TRUE WHERE id = $1").bind(over_plan.id).execute(&pool).await.unwrap();
        let disabled = save(RouteStatus::Active).await;
        repo.block_route(disabled.id, &admin("phishing report")).await.unwrap();
        let everything = save(malware).await;
        sqlx::query("UPDATE routes SET suspended_by_plan = TRUE WHERE id = $1").bind(everything.id).execute(&pool).await.unwrap();
        repo.block_route(everything.id, &admin("abuse")).await.unwrap();
        // A variant is not a route of its own.
        routes.create(&Route { id: Uuid::new_v4(), switch: "mobile".into(), ..active.clone() }, None).await.unwrap();

        let all = repo.routes(of_owner(&owner)).await.unwrap().items;
        assert_eq!(all.len(), 5, "main routes only");
        let ids = |status| {
            let repo = &repo;
            let owner = owner.clone();
            async move {
                let mut ids: Vec<Uuid> = repo
                    .routes(RouteFiltersAdmin { status: Some(status), ..of_owner(&owner) })
                    .await
                    .unwrap()
                    .items
                    .iter()
                    .map(|r| r.id)
                    .collect();
                ids.sort();
                ids
            }
        };
        let sorted = |mut v: Vec<Uuid>| {
            v.sort();
            v
        };
        assert_eq!(ids(EffectiveStatus::Active).await, [active.id]);
        assert_eq!(ids(EffectiveStatus::Safety).await, [unsafe_route.id]);
        assert_eq!(ids(EffectiveStatus::Plan).await, [over_plan.id]);
        assert_eq!(ids(EffectiveStatus::Admin).await, sorted(vec![disabled.id, everything.id]));

        let listed = repo.route(unsafe_route.id).await.unwrap().unwrap();
        assert_eq!(listed.threat.as_deref(), Some("MALWARE"));
        assert_eq!(listed.owner_id.as_deref(), Some(owner.as_str()));
        assert!(listed.workspace.is_some());
        let blocked = repo.route(disabled.id).await.unwrap().unwrap();
        assert_eq!(blocked.admin_block_reason.as_deref(), Some("phishing report"));
        assert_eq!(blocked.admin_blocked_by.as_deref(), Some("admin-1"));
        let by_threat =
            repo.routes(RouteFiltersAdmin { threat: Some("MALWARE".into()), ..of_owner(&owner) }).await.unwrap().items;
        assert_eq!(by_threat.len(), 2, "the threat type of both safety-blocked routes");

        // Blocking the Owner serves every one of their routes as blocked by an admin.
        repo.block_user(&owner, &admin("spam")).await.unwrap();
        assert_eq!(ids(EffectiveStatus::Admin).await.len(), 5);
        assert!(repo.route(active.id).await.unwrap().unwrap().owner_blocked);
        assert!(repo.route(Uuid::new_v4()).await.unwrap().is_none());
    }

    #[tokio::test]
    #[ignore = "needs PostgreSQL"]
    async fn routes_search_and_pages_newest_first() {
        let pool = test_pool().await;
        let repo = PgAdminRepository::new(pool.clone());
        let routes = PgRouteRepository::new(pool.clone());
        let (first, workspace) = saved_route(&pool, RouteStatus::Active).await;
        let owner = first.properties.owner_id.clone().unwrap();
        let mut ids = vec![first.id];
        for dest in ["https://shop.example/sale", "https://blog.example/post"] {
            let route = Route { dest: Some(dest.into()), ..route_for(&owner, workspace, "main") };
            sqlx::query("SELECT pg_sleep(0.01)").execute(&pool).await.unwrap();
            ids.push(routes.create(&route, None).await.unwrap().id);
        }
        let found = repo.routes(RouteFiltersAdmin { q: Some("SHOP.example".into()), ..of_owner(&owner) }).await.unwrap();
        assert_eq!(found.items.iter().map(|r| r.id).collect::<Vec<_>>(), [ids[1]]);
        let pattern = repo.routes(RouteFiltersAdmin { q: Some("%".into()), ..of_owner(&owner) }).await.unwrap();
        assert!(pattern.items.is_empty(), "% is taken literally");

        let page = repo.routes(RouteFiltersAdmin { limit: 2, ..of_owner(&owner) }).await.unwrap();
        assert_eq!(page.items.iter().map(|r| r.id).collect::<Vec<_>>(), [ids[2], ids[1]]);
        let cursor = Cursor::parse(page.next_cursor.as_deref().unwrap()).unwrap();
        let rest = repo.routes(RouteFiltersAdmin { limit: 2, cursor: Some(cursor), ..of_owner(&owner) }).await.unwrap();
        assert_eq!(rest.items.iter().map(|r| r.id).collect::<Vec<_>>(), [ids[0]]);
        assert!(rest.next_cursor.is_none());
    }

    /// A domain of its own; returns its id and name.
    async fn own_domain(pool: &PgPool, owner: &str) -> (Uuid, String) {
        let (id, name) = (Uuid::new_v4(), format!("go-{}.acme.test", Uuid::new_v4().simple()));
        sqlx::query("INSERT INTO route_domains (id, name, owner_id) VALUES ($1, $2, $3)")
            .bind(id).bind(&name).bind(owner).execute(pool).await.unwrap();
        (id, name)
    }

    #[tokio::test]
    #[ignore = "needs PostgreSQL"]
    async fn routes_are_found_by_short_url_and_domain() {
        let pool = test_pool().await;
        let repo = PgAdminRepository::new(pool.clone());
        let routes = PgRouteRepository::new(pool.clone());
        // No domain: found by its link alone.
        let (bare, workspace) = saved_route(&pool, RouteStatus::Active).await;
        let owner = bare.properties.owner_id.clone().unwrap();
        let (domain_id, domain) = own_domain(&pool, &owner).await;
        let (_, other_domain) = own_domain(&pool, &owner).await;
        let mut ids = Vec::new();
        for (link, dest) in [("spring", "https://shop.example/sale?id=7"), ("50_off", "https://shop.example/x")] {
            let route = Route {
                link: link.into(),
                dest: Some(dest.into()),
                domain_id: Some(domain_id),
                ..route_for(&owner, workspace, "main")
            };
            ids.push(routes.create(&route, None).await.unwrap().id);
        }
        let (spring, off) = (ids[0], ids[1]);
        let find = |q: String| {
            let (repo, owner) = (&repo, &owner);
            async move {
                let page = repo.routes(RouteFiltersAdmin { q: Some(q), ..of_owner(owner) }).await.unwrap();
                page.items.iter().map(|r| r.id).collect::<Vec<_>>()
            }
        };
        assert_eq!(find(format!("https://{domain}/Spring?utm_source=mail")).await, [spring]);
        assert_eq!(find(format!("{}/spr", &domain[3..])).await, [spring], "part of the domain and path");
        assert_eq!(find("https://shop.example/sale?id=7".into()).await, [spring], "destination, query included");
        assert_eq!(find(bare.link.to_uppercase()).await, [bare.id], "no domain");
        assert_eq!(find(format!("{domain}/50_o")).await, [off]);
        assert!(find(format!("{domain}/50%o")).await.is_empty(), "% is taken literally");
        assert!(find(format!("{domain}/sprin_")).await.is_empty(), "_ is taken literally");
        assert!(find("?nothing=here".into()).await.is_empty(), "an empty short URL matches nothing");

        let on = |d: DomainFilter| {
            let (repo, owner) = (&repo, &owner);
            async move {
                let page = repo.routes(RouteFiltersAdmin { domain: Some(d), ..of_owner(owner) }).await.unwrap();
                page.items.len()
            }
        };
        assert_eq!(on(DomainFilter::parse(&domain_id.to_string())).await, 2);
        assert_eq!(on(DomainFilter::parse(&domain.to_uppercase())).await, 2);
        assert_eq!(on(DomainFilter::parse(&other_domain)).await, 0);
        assert_eq!(on(DomainFilter::parse("unknown.example")).await, 0);
        assert_eq!(on(DomainFilter::parse(&domain[3..])).await, 0, "the whole name");
    }

    /// The status names one block; the flags name them all.
    #[tokio::test]
    #[ignore = "needs PostgreSQL"]
    async fn safety_blocks_and_plan_suspensions_show_under_other_blocks() {
        let pool = test_pool().await;
        let repo = PgAdminRepository::new(pool.clone());
        let malware = RouteStatus::Blocked(BlockedReason::Reasoned("MALWARE".into()));
        let (route, _) = saved_route(&pool, malware).await;
        let seen = || async {
            let r = repo.route(route.id).await.unwrap().unwrap();
            (r.status, r.safety_blocked, r.plan_suspended, r.owner_blocked)
        };
        sqlx::query("UPDATE routes SET status_reason = NULL WHERE id = $1").bind(route.id).execute(&pool).await.unwrap();
        assert_eq!(seen().await, (EffectiveStatus::Safety, true, false, false), "without a reason");
        assert_eq!(repo.route(route.id).await.unwrap().unwrap().threat, None);

        sqlx::query("UPDATE routes SET suspended_by_plan = TRUE WHERE id = $1").bind(route.id).execute(&pool).await.unwrap();
        assert_eq!(seen().await, (EffectiveStatus::Plan, true, true, false));

        repo.block_user(route.properties.owner_id.as_deref().unwrap(), &admin("spam")).await.unwrap();
        assert_eq!(seen().await, (EffectiveStatus::Admin, true, true, true));

        repo.unblock_route(route.id, &admin("false positive")).await.unwrap();
        assert_eq!(seen().await, (EffectiveStatus::Admin, false, true, true), "only its own block is lifted");
    }

    #[tokio::test]
    #[ignore = "needs PostgreSQL"]
    async fn users_come_with_the_grants_the_code_knows() {
        let pool = test_pool().await;
        let repo = PgAdminRepository::new(pool.clone());
        let user = insert_user(&pool).await;
        let grants = || async {
            let filters = UserFilters { q: Some(user.clone()), limit: 50, ..Default::default() };
            let page = repo.users(filters).await.unwrap();
            page.items[0].grants.iter().map(|g| (g.key.clone(), g.value.clone())).collect::<Vec<_>>()
        };
        assert!(grants().await.is_empty());
        for (key, value) in [("routes", json!(500)), ("mcp", json!(true)), ("workspaces", json!(null)), ("retired_key", json!(1))] {
            sqlx::query("INSERT INTO user_entitlement_grants (user_id, key, value, created_by) VALUES ($1, $2, $3, 'admin-1')")
                .bind(&user).bind(key).bind(value).execute(&pool).await.unwrap();
        }
        let expected = [("mcp", json!(true)), ("routes", json!(500)), ("workspaces", json!(null))];
        assert_eq!(grants().await, expected.map(|(k, v)| (k.to_string(), v)));
    }

    #[tokio::test]
    #[ignore = "needs PostgreSQL"]
    async fn audit_entries_name_their_target() {
        let pool = test_pool().await;
        let repo = PgAdminRepository::new(pool.clone());
        let (bare, workspace) = saved_route(&pool, RouteStatus::Active).await;
        let owner = bare.properties.owner_id.clone().unwrap();
        let (domain_id, domain) = own_domain(&pool, &owner).await;
        let on_domain = Route { link: "spring".into(), domain_id: Some(domain_id), ..route_for(&owner, workspace, "main") };
        let on_domain = PgRouteRepository::new(pool.clone()).create(&on_domain, None).await.unwrap();
        let (plan, _) = own_plan(&pool).await;
        let label = |target: AuditTarget, id: String, before: Option<serde_json::Value>| {
            let (pool, repo) = (&pool, &repo);
            async move {
                let entry = AuditEntry::new(&admin("x"), "test", target, id.as_str(), before, None);
                insert(pool, &entry).await;
                let filters = AuditFilters { target_id: Some(id), limit: 1, ..Default::default() };
                repo.audit(filters).await.unwrap().items.remove(0).target_label
            }
        };
        assert_eq!(label(AuditTarget::User, owner.clone(), None).await, Some(format!("{owner}@example.test")));
        assert_eq!(label(AuditTarget::Route, bare.id.to_string(), None).await, Some(bare.link.clone()));
        assert_eq!(
            label(AuditTarget::Route, on_domain.id.to_string(), None).await,
            Some(format!("https://{domain}/spring"))
        );
        assert_eq!(label(AuditTarget::Plan, plan.to_string(), None).await.as_deref(), Some("Test plan"));
        let gone = || Uuid::new_v4().to_string();
        assert_eq!(label(AuditTarget::Route, gone(), None).await, None, "a deleted route");
        let before = Some(json!({ "name": "Pro" }));
        assert_eq!(label(AuditTarget::Plan, gone(), before).await.as_deref(), Some("Pro"), "a deleted plan");
    }

    #[tokio::test]
    #[ignore = "needs PostgreSQL"]
    async fn users_are_counted_per_plan_and_filtered() {
        let pool = test_pool().await;
        let repo = PgAdminRepository::new(pool.clone());
        let (plan, key) = own_plan(&pool).await;
        let (route, _) = saved_route(&pool, RouteStatus::Active).await;
        let owner = route.properties.owner_id.clone().unwrap();
        let others = [insert_user(&pool).await, insert_user(&pool).await];
        for user in [&owner, &others[0], &others[1]] {
            put_on(&pool, user, plan).await;
        }
        sqlx::query("UPDATE users SET name = 'Wile E. Coyote', email = $2 WHERE id = $1")
            .bind(&others[0]).bind(format!("{}@acme.com", others[0])).execute(&pool).await.unwrap();
        repo.block_user(&others[1], &admin("spam campaign")).await.unwrap();

        let overview = repo.overview().await.unwrap();
        let mine = overview.users_by_plan.iter().find(|p| p.plan_id == plan).unwrap();
        assert_eq!((mine.key.as_str(), mine.users), (key.as_str(), 3));
        assert!(overview.blocked_users >= 1 && overview.users >= 3);
        let r = &overview.routes;
        assert_eq!(r.total, r.active + r.safety + r.admin + r.plan, "each route counted once");

        let on_plan = UserFilters { plan_id: Some(plan), limit: 50, ..Default::default() };
        let all = repo.users(on_plan.clone()).await.unwrap().items;
        assert_eq!(all.len(), 3);
        let o = all.iter().find(|u| u.id == owner).unwrap();
        assert_eq!((o.owned_workspaces, o.routes, o.plan_key.as_str()), (1, 1, key.as_str()));

        let acme = repo.users(UserFilters { q: Some("ACME.com".into()), ..on_plan.clone() }).await.unwrap().items;
        assert_eq!(acme.iter().map(|u| u.id.clone()).collect::<Vec<_>>(), [others[0].clone()]);
        let by_name = repo.users(UserFilters { q: Some("coyote".into()), ..on_plan.clone() }).await.unwrap().items;
        assert_eq!(by_name.len(), 1);

        let blocked = repo.users(UserFilters { blocked: Some(true), ..on_plan.clone() }).await.unwrap().items;
        assert_eq!(blocked.len(), 1);
        assert_eq!(blocked[0].id, others[1]);
        assert_eq!(blocked[0].blocked_reason.as_deref(), Some("spam campaign"));
        assert!(blocked[0].blocked_at.is_some());
        assert_eq!(repo.users(UserFilters { blocked: Some(false), ..on_plan.clone() }).await.unwrap().items.len(), 2);

        let first = repo.users(UserFilters { limit: 2, ..on_plan.clone() }).await.unwrap();
        assert_eq!(first.items.len(), 2);
        let cursor = Cursor::<String>::parse(first.next_cursor.as_deref().unwrap()).unwrap();
        let rest = repo.users(UserFilters { limit: 2, cursor: Some(cursor), ..on_plan }).await.unwrap();
        assert_eq!(rest.items.len(), 1);
        assert!(rest.items.iter().all(|u| first.items.iter().all(|f| f.id != u.id)));

        let detail = repo.user(&owner).await.unwrap().unwrap();
        assert_eq!(detail.workspaces.len(), 1);
        assert_eq!((detail.workspaces[0].routes, detail.workspaces[0].members), (1, 1));
        assert!(repo.user("nobody-at-all").await.unwrap().is_none());
    }

    async fn insert(pool: &PgPool, entry: &AuditEntry) {
        let mut tx = pool.begin().await.unwrap();
        audit_log::record(&mut tx, entry).await.unwrap();
        tx.commit().await.unwrap();
    }

    #[tokio::test]
    #[ignore = "needs PostgreSQL"]
    async fn audit_filters_and_pages_newest_first() {
        let pool = test_pool().await;
        let repo = PgAdminRepository::new(pool.clone());
        // A target id of its own keeps other tests' entries out.
        let route = Uuid::new_v4().to_string();
        let (a1, a2) = (format!("a1-{route}"), format!("a2-{route}"));
        let now = Utc::now();
        let mut ids = Vec::new();
        for (i, (actor, action)) in
            [(&a1, actions::ROUTE_BLOCK), (&a2, actions::ROUTE_UNBLOCK), (&a1, actions::ROUTE_BLOCK)].iter().enumerate()
        {
            let mut entry = AuditEntry::new(&Actor::new(actor.as_str(), None), action, AuditTarget::Route, &route, None, None);
            entry.at = now - Duration::minutes(10 - i as i64);
            insert(&pool, &entry).await;
            ids.push(entry.id);
        }
        let of_route = AuditFilters { target_id: Some(route.clone()), limit: 10, ..Default::default() };

        let all = repo.audit(of_route.clone()).await.unwrap();
        assert_eq!(all.items.iter().map(|e| e.id).collect::<Vec<_>>(), [ids[2], ids[1], ids[0]], "newest first");
        assert!(all.next_cursor.is_none());

        let by_actor = repo.audit(AuditFilters { actor_id: Some(a2.clone()), ..of_route.clone() }).await.unwrap();
        assert_eq!(by_actor.items.len(), 1);
        let by_action =
            repo.audit(AuditFilters { action: Some(actions::ROUTE_BLOCK.into()), ..of_route.clone() }).await.unwrap();
        assert_eq!(by_action.items.len(), 2);
        let by_type = repo.audit(AuditFilters { target_type: Some("user".into()), ..of_route.clone() }).await.unwrap();
        assert!(by_type.items.is_empty());
        let window = AuditFilters {
            from: Some(now - Duration::minutes(9) - Duration::seconds(30)),
            to: Some(now - Duration::minutes(8) - Duration::seconds(30)),
            ..of_route.clone()
        };
        assert_eq!(repo.audit(window).await.unwrap().items.iter().map(|e| e.id).collect::<Vec<_>>(), [ids[1]]);

        let first = repo.audit(AuditFilters { limit: 2, ..of_route.clone() }).await.unwrap();
        assert_eq!(first.items.len(), 2);
        let cursor = Cursor::parse(first.next_cursor.as_deref().unwrap()).unwrap();
        let second = repo.audit(AuditFilters { limit: 2, cursor: Some(cursor), ..of_route }).await.unwrap();
        assert_eq!(second.items.iter().map(|e| e.id).collect::<Vec<_>>(), [ids[0]]);
        assert!(second.next_cursor.is_none());
    }
}
