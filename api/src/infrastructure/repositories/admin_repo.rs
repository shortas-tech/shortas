//! Cross-tenant reads and writes for system admins.

use async_trait::async_trait;
use serde_json::json;
use sqlx::{PgPool, Postgres, Row, Transaction};
use uuid::Uuid;

use super::{admin_query, admin_tenants_query, audit_log};
use super::plan_repo::queue_message;
use super::route_safety_repo as safety;
use crate::domain::entities::{
    actions, Actor, ApiError, AuditEntry, AuditTarget, ErrorCode, Findings, OutboxMessage, Result, RouteSafety,
    SafetyDecision,
};
use crate::domain::traits::{
    AdminDomain, AdminInvitation, AdminMember, AdminRepository, AdminRoute, AdminUser, AdminUserDetail, AdminWorkspace, AuditFilters,
    Cursor, DomainFiltersAdmin, Overview, Page, RouteFiltersAdmin, UserFilters, WorkspaceFilters,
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
    safety: Option<RouteSafety>,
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
            safety: safety::load(tx, route_id).await?,
        })
    }

    /// What the last check found: nothing if it passed.
    fn flagged(&self) -> Findings {
        self.safety.as_ref().filter(|s| s.cleared_at.is_none()).map(|s| s.findings.clone()).unwrap_or_default()
    }

    /// Refuse a decision about anything but the current safety block.
    fn check_reviewed(&self, reviewed: &Findings) -> Result<()> {
        if self.status == "Active" {
            return Err(ApiError::conflict("The route no longer has a safety block"));
        }
        if self.flagged() != *reviewed {
            return Err(ApiError::conflict("The flagged addresses have changed: review the route again"));
        }
        Ok(())
    }

    /// As the audit log records it. The admin's reason is private to admins.
    fn json(&self) -> serde_json::Value {
        json!({
            "admin_blocked": self.admin_blocked,
            "admin_block_reason": self.admin_block_reason,
            "status": self.status,
            "status_reason": self.status_reason,
            "flagged": self.flagged(),
            "decision": self.safety.as_ref().and_then(|s| s.decision),
            "decided_findings": self.safety.as_ref().map(|s| &s.decided_findings),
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
        json!({ "blocked": self.blocked, "blocked_reason": self.reason })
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

    async fn domains(&self, filters: DomainFiltersAdmin) -> Result<Page<AdminDomain>> {
        admin_tenants_query::domains(&self.pool, &filters).await
    }

    async fn domain(&self, domain_id: Uuid) -> Result<Option<(AdminDomain, Option<String>)>> {
        admin_tenants_query::domain(&self.pool, domain_id).await
    }

    async fn workspaces(&self, filters: WorkspaceFilters) -> Result<Page<AdminWorkspace>> {
        admin_tenants_query::workspaces(&self.pool, &filters).await
    }

    async fn workspace(&self, workspace_id: Uuid) -> Result<Option<AdminWorkspace>> {
        admin_tenants_query::workspace(&self.pool, workspace_id).await
    }

    async fn members(&self, workspace_id: Uuid, cursor: Option<Cursor>, limit: i64) -> Result<Page<AdminMember>> {
        admin_tenants_query::members(&self.pool, workspace_id, cursor, limit).await
    }

    async fn invitations(&self, workspace_id: Uuid, cursor: Option<Cursor>, limit: i64) -> Result<Page<AdminInvitation>> {
        admin_tenants_query::invitations(&self.pool, workspace_id, cursor, limit).await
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
        if before.safety.as_ref().is_some_and(|s| s.decision == Some(SafetyDecision::Allowed)) {
            safety::decide(&mut tx, route_id, None, by).await?;
        }
        finish(tx, route_id, by, actions::ROUTE_BLOCK, &before).await
    }

    async fn unblock_route(&self, route_id: Uuid, reviewed: Option<Findings>, by: &Actor) -> Result<()> {
        reason(by)?;
        let mut tx = self.pool.begin().await.map_err(db_err)?;
        let before = RouteBlock::lock(&mut tx, route_id).await?;
        match &reviewed {
            Some(reviewed) => {
                before.check_reviewed(reviewed)?;
                safety::decide(&mut tx, route_id, Some((SafetyDecision::Allowed, reviewed)), by).await?;
            }
            None if before.status != "Active" => {
                return Err(ApiError::validation("findings are required to lift a safety block"));
            }
            None => {}
        }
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
                safety::count_status_change(&mut tx, workspace_id, false).await?;
            }
        }
        finish(tx, route_id, by, actions::ROUTE_UNBLOCK, &before).await
    }

    async fn keep_blocked(&self, route_id: Uuid, reviewed: Findings, by: &Actor) -> Result<()> {
        reason(by)?;
        let mut tx = self.pool.begin().await.map_err(db_err)?;
        let before = RouteBlock::lock(&mut tx, route_id).await?;
        before.check_reviewed(&reviewed)?;
        safety::decide(&mut tx, route_id, Some((SafetyDecision::Kept, &reviewed)), by).await?;
        let after = RouteBlock::lock(&mut tx, route_id).await?;
        let id = route_id.to_string();
        let action = actions::ROUTE_KEEP_BLOCKED;
        let entry = AuditEntry::new(by, action, AuditTarget::Route, &id, Some(before.json()), Some(after.json()));
        audit_log::record(&mut tx, &entry).await?;
        tx.commit().await.map_err(db_err)
    }

    async fn reviews(&self, cursor: Option<Cursor>, limit: i64) -> Result<Page<AdminRoute>> {
        admin_query::reviews(&self.pool, cursor, limit).await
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

        let err = repo.unblock_route(route.id, None, &admin("false positive")).await.unwrap_err();
        assert_eq!(err.status_code(), 400, "a safety block needs what was reviewed");
        repo.unblock_route(route.id, Some(Findings::new()), &admin("false positive")).await.unwrap();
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
        assert_eq!(entries[0].before.as_ref().unwrap()["admin_blocked"], false);
        assert_eq!(entries[0].after.as_ref().unwrap()["admin_blocked"], true);
        assert_eq!(entries[0].after.as_ref().unwrap()["admin_block_reason"], "phishing report");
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
        repo.unblock_route(route.id, None, &admin("reviewed")).await.unwrap();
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
        assert_eq!(repo.unblock_route(route.id, None, &no_reason).await.unwrap_err().status_code(), 400);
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
        assert_eq!(entries[0].after.as_ref().unwrap()["blocked_reason"], "spam campaign");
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

    /// A kept statement can get a plan that ignores its filters, which takes
    /// minutes with many routes.
    #[tokio::test]
    #[ignore = "needs PostgreSQL"]
    async fn route_lists_are_planned_for_their_filters() {
        test_pool().await;
        let url = std::env::var("TEST_DATABASE_URL").unwrap();
        let pool = sqlx::postgres::PgPoolOptions::new().max_connections(1).connect(&url).await.unwrap();
        let repo = PgAdminRepository::new(pool.clone());
        repo.routes(of_owner("nobody")).await.unwrap();
        repo.reviews(None, 1).await.unwrap();
        let kept: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM pg_prepared_statements WHERE statement LIKE '%FROM admin_routes%' AND statement NOT LIKE '%pg_prepared%'")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(kept, 0);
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

        repo.unblock_route(route.id, Some(Findings::new()), &admin("false positive")).await.unwrap();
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
        // As recorded before details were in snake_case.
        let before = Some(json!({ "name": "Pro", "isDefault": false, "price": { "amountCents": 900 } }));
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

    use crate::domain::entities::{Finding, SafetyCheck, SafetyVerdict};
    use crate::domain::traits::RouteSafetyRepository;
    use crate::infrastructure::repositories::PgRouteSafetyRepository;
    use chrono::DateTime;

    const A: &str = "https://a.example/x";
    const B: &str = "https://b.example/y";

    fn malware_at(urls: &[&str]) -> Findings {
        urls.iter().map(|url| Finding { url: url.to_string(), threat: "MALWARE".into() }).collect()
    }

    /// Checks and decisions on one main route.
    struct Reviewed {
        pool: PgPool,
        repo: PgAdminRepository,
        id: Uuid,
        workspace: Uuid,
        owner: String,
    }

    impl Reviewed {
        /// An active route with A as destination and B behind a condition.
        async fn new() -> Self {
            let pool = test_pool().await;
            let (route, workspace) = saved_route(&pool, RouteStatus::Active).await;
            let this = Self {
                repo: PgAdminRepository::new(pool.clone()),
                id: route.id,
                workspace,
                owner: route.properties.owner_id.clone().unwrap(),
                pool,
            };
            this.point_at(&[A, B]).await;
            this
        }

        async fn point_at(&self, urls: &[&str]) {
            let policy = match urls.get(1) {
                Some(url) => serde_json::json!({ "type": "Conditional", "conditions": [
                    { "key": "c", "dest": url, "condition": { "and": [] } }
                ]}),
                None => serde_json::json!({ "type": "Basic" }),
            };
            sqlx::query("UPDATE routes SET dest = $2, policy_json = $3 WHERE id = $1")
                .bind(self.id).bind(urls[0]).bind(policy.to_string()).execute(&self.pool).await.unwrap();
            let route = PgRouteRepository::new(self.pool.clone()).get_by_id(self.id).await.unwrap().unwrap();
            assert_eq!(route.web_destinations().into_iter().collect::<Vec<_>>(), urls, "fixture");
        }

        async fn check(&self, verdict: SafetyVerdict, second: i64) {
            let checked_at = DateTime::from_timestamp(1_800_000_000 + second, 0).unwrap();
            let checks = PgRouteSafetyRepository::new(self.pool.clone());
            checks.apply(self.id, &SafetyCheck { checked_at, verdict }).await.unwrap();
        }

        async fn found(&self, findings: Findings, second: i64) {
            let reason = "Safe Browsing: MALWARE".to_string();
            self.check(SafetyVerdict::Unsafe { reason, findings, complete: true }, second).await;
        }

        async fn passed(&self, second: i64) {
            self.check(SafetyVerdict::Safe, second).await;
        }

        async fn route(&self) -> AdminRoute {
            self.repo.route(self.id).await.unwrap().unwrap()
        }

        async fn waiting(&self) -> bool {
            let mut cursor = None;
            loop {
                let page = self.repo.reviews(cursor, 200).await.unwrap();
                if page.items.iter().any(|r| r.id == self.id) {
                    return true;
                }
                match page.next_cursor {
                    Some(next) => cursor = Some(Cursor::parse(&next).unwrap()),
                    None => return false,
                }
            }
        }

        async fn allow(&self, on: Findings) -> Result<()> {
            self.repo.unblock_route(self.id, Some(on), &admin("false positive")).await
        }

        async fn keep(&self, on: Findings) -> Result<()> {
            self.repo.keep_blocked(self.id, on, &admin("phishing kit")).await
        }

        /// Whether it is blocked for safety, checked against the counts.
        async fn blocked(&self) -> bool {
            let blocked = self.route().await.safety_blocked;
            assert_eq!(stats(&self.pool, self.workspace).await, if blocked { (0, 1) } else { (1, 0) });
            blocked
        }
    }

    #[tokio::test]
    #[ignore = "needs PostgreSQL"]
    async fn a_threat_blocks_and_waits_once() {
        let r = Reviewed::new().await;
        r.passed(0).await;
        assert!(r.route().await.safety.is_none(), "a pass on an active route stores nothing");

        r.found(malware_at(&[A]), 10).await;
        assert!(r.blocked().await && r.waiting().await);
        let first = r.route().await;
        assert_eq!(first.threat.as_deref(), Some("Safe Browsing: MALWARE"));
        let safety = first.safety.unwrap();
        assert_eq!(safety.findings, malware_at(&[A]));
        assert_eq!(queued_syncs(&r.pool, r.id).await, 1);

        // Repeated: only the evidence moves on.
        r.found(malware_at(&[A, B]), 20).await;
        assert!(r.blocked().await && r.waiting().await);
        let again = r.route().await.safety.unwrap();
        assert_eq!(again.findings, malware_at(&[A, B]));
        assert_eq!((again.waiting_since, again.flagged_since), (safety.waiting_since, safety.flagged_since));
        assert!(again.last_checked_at > safety.last_checked_at);
        assert_eq!(queued_syncs(&r.pool, r.id).await, 1, "nothing changed for the router");

        // Clear while still waiting: keeps its place, stays blocked.
        r.passed(30).await;
        assert!(r.blocked().await && r.waiting().await);
        let cleared = r.route().await.safety.unwrap();
        assert!(cleared.cleared_at.is_some());
        assert_eq!(cleared.waiting_since, safety.waiting_since);
        assert_eq!(cleared.findings, malware_at(&[A, B]), "what was flagged before");
    }

    #[tokio::test]
    #[ignore = "needs PostgreSQL"]
    async fn results_for_former_destinations_and_deleted_routes_are_ignored() {
        let r = Reviewed::new().await;
        r.point_at(&[A]).await;
        r.found(malware_at(&[B]), 10).await;
        assert!(!r.blocked().await);
        assert!(r.route().await.safety.is_none());
        r.found(malware_at(&[A, B]), 20).await;
        assert_eq!(r.route().await.safety.unwrap().findings, malware_at(&[A]));

        PgRouteRepository::new(r.pool.clone()).delete(r.id).await.unwrap();
        r.found(malware_at(&[A]), 30).await;
        r.passed(40).await;
        let left: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM route_safety WHERE route_id = $1")
            .bind(r.id).fetch_one(&r.pool).await.unwrap();
        assert_eq!(left, 0);
    }

    #[tokio::test]
    #[ignore = "needs PostgreSQL"]
    async fn an_older_verifiers_result_still_blocks() {
        for findings in [malware_at(&["http://normalized.example/"]), Findings::new()] {
            let r = Reviewed::new().await;
            let reason = "Safe Browsing: MALWARE".to_string();
            r.check(SafetyVerdict::Unsafe { reason, findings: findings.clone(), complete: false }, 10).await;
            assert!(r.blocked().await && r.waiting().await);
            assert_eq!(r.route().await.safety.unwrap().findings, findings);
        }
    }

    #[tokio::test]
    #[ignore = "needs PostgreSQL"]
    async fn an_allowed_route_stays_up_until_another_threat() {
        let r = Reviewed::new().await;
        r.found(malware_at(&[A]), 10).await;
        r.allow(malware_at(&[A])).await.unwrap();
        assert!(!r.blocked().await && !r.waiting().await);
        let syncs = queued_syncs(&r.pool, r.id).await;

        r.found(malware_at(&[A]), 20).await;
        assert!(!r.blocked().await && !r.waiting().await, "the reviewed threat");
        r.passed(30).await;
        r.found(malware_at(&[A]), 40).await;
        assert!(!r.blocked().await, "also after it was gone for a while");
        assert_eq!(queued_syncs(&r.pool, r.id).await, syncs);
        let safety = r.route().await.safety.unwrap();
        assert_eq!(safety.decision, Some(SafetyDecision::Allowed));
        assert_eq!(safety.decided_findings, malware_at(&[A]));
        assert_eq!(safety.decided_by.as_deref(), Some("admin-1"));
        assert_eq!(safety.decision_reason.as_deref(), Some("false positive"));

        let allowed = |allowed| {
            let (repo, owner) = (&r.repo, &r.owner);
            async move {
                let filters = RouteFiltersAdmin { allowed: Some(allowed), ..of_owner(owner) };
                repo.routes(filters).await.unwrap().items.len()
            }
        };
        assert_eq!((allowed(true).await, allowed(false).await), (1, 0));

        r.found(malware_at(&[A, B]), 50).await;
        assert!(r.blocked().await && r.waiting().await, "B was not reviewed");
        let safety = r.route().await.safety.unwrap();
        assert_eq!((safety.decision, safety.decided_by), (None, None));
        assert_eq!(safety.findings, malware_at(&[A, B]));
        assert_eq!((allowed(true).await, allowed(false).await), (0, 1));

        // The approval is this route's alone.
        let other = Reviewed::new().await;
        other.found(malware_at(&[A]), 60).await;
        assert!(other.blocked().await);
    }

    #[tokio::test]
    #[ignore = "needs PostgreSQL"]
    async fn a_kept_block_comes_back_when_something_changes() {
        let r = Reviewed::new().await;
        r.found(malware_at(&[A]), 10).await;
        r.keep(malware_at(&[A])).await.unwrap();
        assert!(r.blocked().await && !r.waiting().await);
        r.found(malware_at(&[A]), 20).await;
        assert!(r.blocked().await && !r.waiting().await);
        assert_eq!(r.route().await.safety.unwrap().decision, Some(SafetyDecision::Kept));

        r.found(malware_at(&[B]), 30).await;
        assert!(r.blocked().await && r.waiting().await, "another threat");
        r.keep(malware_at(&[B])).await.unwrap();

        r.passed(40).await;
        assert!(r.blocked().await && r.waiting().await, "no longer flagged");
        r.keep(Findings::new()).await.unwrap();
        r.passed(50).await;
        assert!(r.blocked().await && !r.waiting().await, "only when newly clear");

        let entries = audit_of(&r.pool, &r.id.to_string()).await;
        assert_eq!(entries.len(), 3);
        assert_eq!(entries[0].action, actions::ROUTE_KEEP_BLOCKED);
        assert_eq!(entries[0].reason.as_deref(), Some("phishing kit"));
        assert_eq!(entries[0].before.as_ref().unwrap()["decision"], serde_json::Value::Null);
        let after = entries[0].after.as_ref().unwrap();
        assert_eq!((&after["decision"], &after["status"]), (&"kept".into(), &"Blocked".into()));
        assert_eq!(after["decided_findings"][0]["url"], A);
        assert_eq!(entries[2].before.as_ref().unwrap()["flagged"], serde_json::json!([]));
    }

    #[tokio::test]
    #[ignore = "needs PostgreSQL"]
    async fn an_outdated_decision_is_a_conflict() {
        let r = Reviewed::new().await;
        r.found(malware_at(&[A]), 10).await;
        let entries = || async { audit_of(&r.pool, &r.id.to_string()).await.len() };
        for on in [malware_at(&[B]), malware_at(&[A, B]), Findings::new()] {
            assert_eq!(r.allow(on.clone()).await.unwrap_err().status_code(), 409);
            assert_eq!(r.keep(on).await.unwrap_err().status_code(), 409);
        }
        assert!(r.blocked().await && r.waiting().await);
        assert_eq!(entries().await, 0);

        r.passed(20).await;
        assert_eq!(r.allow(malware_at(&[A])).await.unwrap_err().status_code(), 409, "nothing is flagged any more");
        r.allow(Findings::new()).await.unwrap();
        assert_eq!(r.route().await.safety, None, "nothing was approved");
        // A second administrator with the same page open.
        assert_eq!(r.keep(Findings::new()).await.unwrap_err().status_code(), 409);
        assert_eq!(r.allow(Findings::new()).await.unwrap_err().status_code(), 409);
        assert_eq!(entries().await, 1);

        r.found(malware_at(&[A]), 30).await;
        assert!(r.blocked().await && r.waiting().await);
        let anonymous = Actor::new("admin-1", None);
        assert_eq!(r.repo.keep_blocked(r.id, malware_at(&[A]), &anonymous).await.unwrap_err().status_code(), 400);
    }

    /// The decision and its audit entry are stored together or not at all.
    #[tokio::test]
    #[ignore = "needs PostgreSQL"]
    async fn no_decision_without_its_audit_entry() {
        let r = Reviewed::new().await;
        r.found(malware_at(&[A]), 10).await;
        let too_long = Actor::new("x".repeat(256), None).with_reason("phishing").unwrap();
        // Refused by the audit log or by the decision: neither may remain.
        assert!(r.repo.keep_blocked(r.id, malware_at(&[A]), &too_long).await.is_err());

        // Refused by the audit log alone.
        let unlogged = format!("unlogged-{}", Uuid::new_v4().simple());
        let constraint = format!("no_{}", Uuid::new_v4().simple());
        sqlx::query(sqlx::AssertSqlSafe(format!("ALTER TABLE admin_audit_log ADD CONSTRAINT {constraint} CHECK (actor_id <> '{unlogged}') NOT VALID")))
            .execute(&r.pool).await.unwrap();
        let by = Actor::new(unlogged.as_str(), None).with_reason("phishing").unwrap();
        let kept = r.repo.keep_blocked(r.id, malware_at(&[A]), &by).await;
        let allowed = r.repo.unblock_route(r.id, Some(malware_at(&[A])), &by).await;
        sqlx::query(sqlx::AssertSqlSafe(format!("ALTER TABLE admin_audit_log DROP CONSTRAINT {constraint}"))).execute(&r.pool).await.unwrap();
        assert!(kept.is_err() && allowed.is_err());
        assert!(r.blocked().await && r.waiting().await);
        assert_eq!(r.route().await.safety.unwrap().decision, None);
    }

    #[tokio::test]
    #[ignore = "needs PostgreSQL"]
    async fn an_admin_block_ends_an_approval() {
        let r = Reviewed::new().await;
        r.found(malware_at(&[A]), 10).await;
        r.allow(malware_at(&[A])).await.unwrap();
        r.repo.block_route(r.id, &admin("abuse")).await.unwrap();
        r.repo.unblock_route(r.id, None, &admin("appeal")).await.unwrap();
        assert_eq!(r.route().await.safety, None);
        r.found(malware_at(&[A]), 20).await;
        assert!(r.blocked().await && r.waiting().await);

        // One decision lifts both blocks.
        r.repo.block_route(r.id, &admin("abuse")).await.unwrap();
        r.allow(malware_at(&[A])).await.unwrap();
        assert_eq!(r.route().await.status, EffectiveStatus::Active);
    }

    /// An edit read before a decision and saved after it.
    #[tokio::test]
    #[ignore = "needs PostgreSQL"]
    async fn an_owners_edit_leaves_the_decision_alone() {
        let r = Reviewed::new().await;
        let routes = PgRouteRepository::new(r.pool.clone());
        let active = routes.get_by_id(r.id).await.unwrap().unwrap();
        r.found(malware_at(&[A]), 10).await;
        let blocked = routes.get_by_id(r.id).await.unwrap().unwrap();
        r.keep(malware_at(&[A])).await.unwrap();
        let decided = r.route().await.safety;
        let saved = routes.update(&Route { dest: Some(B.into()), ..active }).await.unwrap();
        assert_eq!(saved.dest.as_deref(), Some(B));
        assert!(r.blocked().await, "an edit from before the block does not lift it");
        assert_eq!(r.route().await.safety, decided);

        r.allow(malware_at(&[A])).await.unwrap();
        let decided = r.route().await.safety;
        routes.update(&blocked).await.unwrap();
        assert!(!r.blocked().await, "nor does one from before the approval block it");
        assert_eq!(r.route().await.safety, decided);
    }

    #[tokio::test]
    #[ignore = "needs PostgreSQL"]
    async fn the_queue_is_longest_waiting_first_without_admin_blocks() {
        let mut all = Vec::new();
        for _ in 0..5 {
            let r = Reviewed::new().await;
            r.found(malware_at(&[A]), 10).await;
            all.push(r);
        }
        let pool = all[0].pool.clone();
        let repo = PgAdminRepository::new(pool.clone());
        // Far in the past, so that they come before every other test's.
        for (r, year) in all.iter().zip([1902, 1901, 1901, 1900, 1900]) {
            sqlx::query("UPDATE route_safety SET waiting_since = make_timestamptz($2, 1, 1, 0, 0, 0.123456) WHERE route_id = $1")
                .bind(r.id).bind(year).execute(&pool).await.unwrap();
        }
        let before = repo.overview().await.unwrap().waiting_for_review;
        repo.block_route(all[3].id, &admin("abuse")).await.unwrap();
        repo.block_user(&all[4].owner, &admin("spam")).await.unwrap();
        sqlx::query("UPDATE routes SET suspended_by_plan = TRUE WHERE id = $1").bind(all[0].id).execute(&pool).await.unwrap();
        assert!(before >= 5);

        let mut tied = [all[1].id, all[2].id];
        tied.sort();
        let first = repo.reviews(None, 1).await.unwrap();
        assert_eq!(first.items.iter().map(|r| r.id).collect::<Vec<_>>(), tied[..1]);
        let cursor = Cursor::parse(&first.next_cursor.unwrap()).unwrap();
        let next = repo.reviews(Some(cursor), 2).await.unwrap();
        assert_eq!(next.items.iter().map(|r| r.id).collect::<Vec<_>>(), [tied[1], all[0].id]);
        assert_eq!(next.items[1].status, EffectiveStatus::Plan, "a plan suspension does not hide it");
        assert!(!all[3].waiting().await && !all[4].waiting().await);

        // Back once the Owner is unblocked.
        repo.unblock_user(&all[4].owner, &admin("appeal")).await.unwrap();
        assert!(all[4].waiting().await);
        for r in &all {
            sqlx::query("DELETE FROM route_safety WHERE route_id = $1").bind(r.id).execute(&pool).await.unwrap();
        }
    }

    /// The migration's own statement, on routes of each kind.
    #[tokio::test]
    #[ignore = "needs PostgreSQL"]
    async fn the_migration_queues_existing_safety_blocks() {
        let pool = test_pool().await;
        let malware = || RouteStatus::Blocked(BlockedReason::Reasoned("MALWARE".into()));
        let (active, _) = saved_route(&pool, RouteStatus::Active).await;
        let (blocked, _) = saved_route(&pool, malware()).await;
        let (stopped, _) = saved_route(&pool, RouteStatus::Active).await;
        PgAdminRepository::new(pool.clone()).block_route(stopped.id, &admin("abuse")).await.unwrap();
        let variant = Route { id: Uuid::new_v4(), switch: "mobile".into(), status: malware(), ..active.clone() };
        PgRouteRepository::new(pool.clone()).create(&variant, None).await.unwrap();

        let migration = include_str!("../../../migrations/20240117000000_route_safety.sql");
        let insert = migration[migration.find("INSERT INTO route_safety").unwrap()..].trim().trim_end_matches(';');
        let ids = vec![active.id, blocked.id, stopped.id, variant.id];
        sqlx::query(sqlx::AssertSqlSafe(format!("{insert} AND id = ANY($1)"))).bind(&ids).execute(&pool).await.unwrap();
        let rows: Vec<(Uuid, bool)> = sqlx::query_as(
            "SELECT s.route_id, s.waiting_since = r.updated_at FROM route_safety s JOIN routes r ON r.id = s.route_id \
             WHERE s.route_id = ANY($1)",
        )
        .bind(&ids)
        .fetch_all(&pool)
        .await
        .unwrap();
        assert_eq!(rows, [(blocked.id, true)]);
    }
}
