//! Workspace repository implementation using SQLx.

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sqlx::{PgPool, Row};
use uuid::Uuid;

use super::conversion_repo::queue_propagation;
use super::plan_limits;
use super::route_coverage;
use crate::domain::entities::{ApiError, EntitlementKey, Result, UserWorkspace, Workspace};
use crate::domain::traits::{WorkspaceRepository, WorkspaceStats};

fn still_has_routes(count: i64) -> ApiError {
    let (routes, them) = if count == 1 { ("route", "it") } else { ("routes", "them") };
    ApiError::conflict(format!("This workspace still has {count} {routes}. Move or delete {them} first."))
}

/// PostgreSQL workspace repository.
pub struct PgWorkspaceRepository {
    pool: PgPool,
}

impl PgWorkspaceRepository {
    /// `guard` is the member limit and the invitation being accepted.
    async fn insert_member(
        &self,
        membership: &UserWorkspace,
        guard: Option<(Option<u64>, Option<Uuid>)>,
    ) -> Result<UserWorkspace> {
        let mut tx = self.pool.begin().await.map_err(|e| ApiError::internal(e.to_string()))?;
        if let Some((limit, accepting)) = guard {
            plan_limits::guard_members(&mut tx, membership.workspace_id, limit, accepting).await?;
        }

        sqlx::query(
            r#"
            INSERT INTO user_workspaces (id, user_id, workspace_id, role, joined_at)
            VALUES ($1, $2, $3, $4, $5)
            "#,
        )
        .bind(membership.id)
        .bind(&membership.user_id)
        .bind(membership.workspace_id)
        .bind(&membership.role)
        .bind(Utc::now())
        .execute(&mut *tx)
        .await
        .map_err(|e| {
            // SQLSTATE 23505 = unique_violation - the (user_id, workspace_id)
            // uniqueness check in the controller is still subject to a race,
            // so surface the DB's own guard as a clean conflict instead of a
            // raw constraint-violation message under a 500.
            if e.as_database_error().and_then(|db| db.code()).as_deref() == Some("23505") {
                ApiError::conflict("This user is already a member of the workspace")
            } else {
                ApiError::internal(e.to_string())
            }
        })?;

        sqlx::query(
            "UPDATE workspace_stats SET member_count = member_count + 1, updated_at = NOW() WHERE workspace_id = $1",
        )
        .bind(membership.workspace_id)
        .execute(&mut *tx)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;

        tx.commit().await.map_err(|e| ApiError::internal(e.to_string()))?;

        self.get_membership(membership.workspace_id, &membership.user_id)
            .await?
            .ok_or_else(|| ApiError::internal("Failed to retrieve created membership"))
    }

    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    fn map_workspace_row(row: &sqlx::postgres::PgRow) -> Result<Workspace> {
        let id: Uuid = row.try_get("id").map_err(|e| ApiError::internal(e.to_string()))?;
        let name: String = row.try_get("name").unwrap_or_default();
        let description: String = row.try_get("description").unwrap_or_default();
        let workspace_type: String = row.try_get("type").unwrap_or_else(|_| "User".to_string());
        let created_at: Option<DateTime<Utc>> = row.try_get("created_at").ok();
        let updated_at: Option<DateTime<Utc>> = row.try_get("updated_at").ok();

        Ok(Workspace {
            id,
            name,
            description,
            workspace_type,
            created_at,
            updated_at,
            suspended_by_plan: row.try_get("suspended_by_plan").unwrap_or(false),
        })
    }

    fn map_membership_row(row: &sqlx::postgres::PgRow) -> Result<UserWorkspace> {
        let id: Uuid = row.try_get("id").map_err(|e| ApiError::internal(e.to_string()))?;
        let user_id: String = row.try_get("user_id").unwrap_or_default();
        let workspace_id: Uuid = row.try_get("workspace_id").unwrap_or_default();
        let role: String = row.try_get("role").unwrap_or_else(|_| "Member".to_string());
        let joined_at: Option<DateTime<Utc>> = row.try_get("joined_at").ok();

        Ok(UserWorkspace {
            id,
            user_id,
            workspace_id,
            role,
            joined_at,
            suspended_by_plan: row.try_get("suspended_by_plan").unwrap_or(false),
        })
    }
}

#[async_trait]
impl WorkspaceRepository for PgWorkspaceRepository {
    async fn get_by_id(&self, id: Uuid) -> Result<Option<Workspace>> {
        let row = sqlx::query("SELECT * FROM workspaces WHERE id = $1")
            .bind(id)
            .fetch_optional(&self.pool)
            .await
            .map_err(|e| ApiError::internal(e.to_string()))?;

        match row {
            Some(r) => Ok(Some(Self::map_workspace_row(&r)?)),
            None => Ok(None),
        }
    }

    async fn list_by_user(&self, user_id: &str) -> Result<Vec<Workspace>> {
        let rows = sqlx::query(
            r#"
            SELECT w.* FROM workspaces w
            JOIN user_workspaces uw ON w.id = uw.workspace_id
            WHERE uw.user_id = $1
            ORDER BY w.created_at
            "#,
        )
        .bind(user_id)
        .fetch_all(&self.pool)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;

        Ok(rows.iter().filter_map(|r| Self::map_workspace_row(r).ok()).collect())
    }

    async fn create(&self, workspace: &Workspace) -> Result<Workspace> {
        let mut tx = self.pool.begin().await.map_err(|e| ApiError::internal(e.to_string()))?;

        sqlx::query(
            r#"
            INSERT INTO workspaces (id, name, description, type, created_at, updated_at)
            VALUES ($1, $2, $3, $4, $5, $6)
            "#,
        )
        .bind(workspace.id)
        .bind(&workspace.name)
        .bind(&workspace.description)
        .bind(&workspace.workspace_type)
        .bind(Utc::now())
        .bind(Utc::now())
        .execute(&mut *tx)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;

        // Seed the stats row so route_repo/add_member's plain `UPDATE
        // workspace_stats ...` (no upsert, see route_repo.rs) always has a
        // row to increment.
        sqlx::query(
            "INSERT INTO workspace_stats (workspace_id, route_count, active_route_count, blocked_route_count, member_count, updated_at) \
             VALUES ($1, 0, 0, 0, 0, NOW())",
        )
        .bind(workspace.id)
        .execute(&mut *tx)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;

        tx.commit().await.map_err(|e| ApiError::internal(e.to_string()))?;

        self.get_by_id(workspace.id)
            .await?
            .ok_or_else(|| ApiError::internal("Failed to retrieve created workspace"))
    }

    async fn create_owned(&self, workspace: &Workspace, owner_id: &str, limit: Option<u64>) -> Result<Workspace> {
        let db = |e: sqlx::Error| ApiError::internal(e.to_string());
        let mut tx = self.pool.begin().await.map_err(db)?;

        plan_limits::lock(&mut tx, &plan_limits::owner_lock(owner_id)).await?;
        let used: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM workspaces w JOIN user_workspaces uw ON uw.workspace_id = w.id \
             WHERE uw.user_id = $1 AND uw.role = 'Owner' AND w.type <> 'System'",
        )
        .bind(owner_id)
        .fetch_one(&mut *tx)
        .await
        .map_err(db)?;
        plan_limits::check(EntitlementKey::Workspaces, limit, used)?;

        sqlx::query(
            "INSERT INTO workspaces (id, name, description, type, created_at, updated_at) \
             VALUES ($1, $2, $3, $4, NOW(), NOW())",
        )
        .bind(workspace.id)
        .bind(&workspace.name)
        .bind(&workspace.description)
        .bind(&workspace.workspace_type)
        .execute(&mut *tx)
        .await
        .map_err(db)?;
        sqlx::query(
            "INSERT INTO workspace_stats (workspace_id, route_count, active_route_count, blocked_route_count, member_count, updated_at) \
             VALUES ($1, 0, 0, 0, 1, NOW())",
        )
        .bind(workspace.id)
        .execute(&mut *tx)
        .await
        .map_err(db)?;
        sqlx::query(
            "INSERT INTO user_workspaces (id, user_id, workspace_id, role, joined_at) VALUES ($1, $2, $3, 'Owner', NOW())",
        )
        .bind(Uuid::new_v4())
        .bind(owner_id)
        .bind(workspace.id)
        .execute(&mut *tx)
        .await
        .map_err(db)?;

        tx.commit().await.map_err(db)?;
        self.get_by_id(workspace.id)
            .await?
            .ok_or_else(|| ApiError::internal("Failed to retrieve created workspace"))
    }

    async fn update(&self, workspace: &Workspace) -> Result<Workspace> {
        sqlx::query(
            r#"
            UPDATE workspaces
            SET name = $2, description = $3, updated_at = NOW()
            WHERE id = $1
            "#,
        )
        .bind(workspace.id)
        .bind(&workspace.name)
        .bind(&workspace.description)
        .execute(&self.pool)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;

        self.get_by_id(workspace.id)
            .await?
            .ok_or_else(|| ApiError::internal("Failed to retrieve updated workspace"))
    }

    async fn delete(&self, id: Uuid) -> Result<()> {
        let db_err = |e: sqlx::Error| ApiError::internal(e.to_string());
        let mut tx = self.pool.begin().await.map_err(db_err)?;

        // Also holds off routes being created in it or moved to it.
        route_coverage::lock_for_conversions(&mut tx, id).await?;
        let routes: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM route_properties p JOIN routes r ON r.id = p.route_id \
             WHERE p.workspace_id = $1 AND r.switch = 'main'",
        )
        .bind(id)
        .fetch_one(&mut *tx)
        .await
        .map_err(db_err)?;
        if routes > 0 {
            return Err(still_has_routes(routes));
        }

        // Conversions disappear with the workspace, so queue stopping them.
        let conversions = sqlx::query("SELECT id, public_key FROM conversions WHERE workspace_id = $1")
            .bind(id)
            .fetch_all(&mut *tx)
            .await
            .map_err(db_err)?;
        for row in conversions {
            let public_key: String = row.try_get("public_key").map_err(db_err)?;
            let conversion_id = row.try_get("id").map_err(db_err)?;
            queue_propagation(&mut tx, id, conversion_id, &public_key).await?;
        }

        // Delete memberships first
        sqlx::query("DELETE FROM user_workspaces WHERE workspace_id = $1")
            .bind(id)
            .execute(&mut *tx)
            .await
            .map_err(db_err)?;

        sqlx::query("DELETE FROM workspaces WHERE id = $1").bind(id).execute(&mut *tx).await.map_err(|e| {
            match e.as_database_error().and_then(|e| e.constraint()) {
                Some("route_properties_workspace_id_fkey") => {
                    ApiError::conflict("This workspace still has routes. Move or delete them first.")
                }
                _ => db_err(e),
            }
        })?;

        tx.commit().await.map_err(db_err)
    }

    async fn get_system_workspace(&self, user_id: &str) -> Result<Option<Workspace>> {
        let row = sqlx::query(
            r#"
            SELECT w.* FROM workspaces w
            JOIN user_workspaces uw ON w.id = uw.workspace_id
            WHERE uw.user_id = $1 AND w.type = 'System' AND uw.role = 'Owner'
            LIMIT 1
            "#,
        )
        .bind(user_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;

        match row {
            Some(r) => Ok(Some(Self::map_workspace_row(&r)?)),
            None => Ok(None),
        }
    }

    async fn create_system_workspace(&self, user_id: &str) -> Result<Workspace> {
        let workspace = Workspace::new("Personal".to_string(), "System".to_string());

        let created = self.create(&workspace).await?;

        // Add user as owner
        let membership = UserWorkspace::new(user_id.to_string(), created.id, "Owner".to_string());
        self.add_member(&membership).await?;

        Ok(created)
    }

    async fn add_member(&self, membership: &UserWorkspace) -> Result<UserWorkspace> {
        self.insert_member(membership, None).await
    }

    async fn add_member_limited(
        &self,
        membership: &UserWorkspace,
        limit: Option<u64>,
        accepting: Option<Uuid>,
    ) -> Result<UserWorkspace> {
        self.insert_member(membership, Some((limit, accepting))).await
    }

    async fn remove_member(&self, workspace_id: Uuid, user_id: &str) -> Result<()> {
        let mut tx = self.pool.begin().await.map_err(|e| ApiError::internal(e.to_string()))?;

        sqlx::query("DELETE FROM user_workspaces WHERE workspace_id = $1 AND user_id = $2")
            .bind(workspace_id)
            .bind(user_id)
            .execute(&mut *tx)
            .await
            .map_err(|e| ApiError::internal(e.to_string()))?;

        // Otherwise they would work again if the person came back.
        sqlx::query("DELETE FROM api_keys WHERE workspace_id = $1 AND user_id = $2")
            .bind(workspace_id)
            .bind(user_id)
            .execute(&mut *tx)
            .await
            .map_err(|e| ApiError::internal(e.to_string()))?;

        sqlx::query(
            "UPDATE workspace_stats SET member_count = GREATEST(member_count - 1, 0), updated_at = NOW() WHERE workspace_id = $1",
        )
        .bind(workspace_id)
        .execute(&mut *tx)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;

        tx.commit().await.map_err(|e| ApiError::internal(e.to_string()))?;

        Ok(())
    }

    async fn get_membership(&self, workspace_id: Uuid, user_id: &str) -> Result<Option<UserWorkspace>> {
        let row = sqlx::query(
            "SELECT * FROM user_workspaces WHERE workspace_id = $1 AND user_id = $2 AND NOT suspended_by_plan",
        )
        .bind(workspace_id)
        .bind(user_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;

        match row {
            Some(r) => Ok(Some(Self::map_membership_row(&r)?)),
            None => Ok(None),
        }
    }

    async fn list_members(&self, workspace_id: Uuid) -> Result<Vec<UserWorkspace>> {
        let rows = sqlx::query("SELECT * FROM user_workspaces WHERE workspace_id = $1 ORDER BY joined_at")
            .bind(workspace_id)
            .fetch_all(&self.pool)
            .await
            .map_err(|e| ApiError::internal(e.to_string()))?;

        Ok(rows.iter().filter_map(|r| Self::map_membership_row(r).ok()).collect())
    }

    async fn update_member_role(&self, workspace_id: Uuid, user_id: &str, role: &str) -> Result<()> {
        sqlx::query(
            "UPDATE user_workspaces SET role = $3 WHERE workspace_id = $1 AND user_id = $2",
        )
        .bind(workspace_id)
        .bind(user_id)
        .bind(role)
        .execute(&self.pool)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;

        Ok(())
    }

    async fn user_has_access(&self, workspace_id: Uuid, user_id: &str) -> Result<bool> {
        let row = sqlx::query(
            "SELECT EXISTS(SELECT 1 FROM user_workspaces WHERE workspace_id = $1 AND user_id = $2 AND NOT suspended_by_plan) as exists",
        )
        .bind(workspace_id)
        .bind(user_id)
        .fetch_one(&self.pool)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;

        Ok(row.try_get::<bool, _>("exists").unwrap_or(false))
    }

    async fn is_membership_suspended(&self, workspace_id: Uuid, user_id: &str) -> Result<bool> {
        sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM user_workspaces \
             WHERE workspace_id = $1 AND user_id = $2 AND suspended_by_plan)",
        )
        .bind(workspace_id)
        .bind(user_id)
        .fetch_one(&self.pool)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))
    }

    async fn get_owner_user_id(&self, workspace_id: Uuid) -> Result<Option<String>> {
        let row = sqlx::query(
            "SELECT user_id FROM user_workspaces WHERE workspace_id = $1 AND role = 'Owner' LIMIT 1",
        )
        .bind(workspace_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;

        Ok(row.and_then(|r| r.try_get::<String, _>("user_id").ok()))
    }

    async fn list_memberships_by_user(&self, user_id: &str) -> Result<Vec<UserWorkspace>> {
        let rows = sqlx::query("SELECT * FROM user_workspaces WHERE user_id = $1")
            .bind(user_id)
            .fetch_all(&self.pool)
            .await
            .map_err(|e| ApiError::internal(e.to_string()))?;

        Ok(rows.iter().filter_map(|r| Self::map_membership_row(r).ok()).collect())
    }

    async fn get_stats(&self, workspace_id: Uuid) -> Result<Option<WorkspaceStats>> {
        let row = sqlx::query("SELECT * FROM workspace_stats WHERE workspace_id = $1")
            .bind(workspace_id)
            .fetch_optional(&self.pool)
            .await
            .map_err(|e| ApiError::internal(e.to_string()))?;

        match row {
            Some(r) => Ok(Some(WorkspaceStats {
                workspace_id: r
                    .try_get("workspace_id")
                    .map_err(|e| ApiError::internal(e.to_string()))?,
                route_count: r.try_get("route_count").unwrap_or(0),
                active_route_count: r.try_get("active_route_count").unwrap_or(0),
                blocked_route_count: r.try_get("blocked_route_count").unwrap_or(0),
                member_count: r.try_get("member_count").unwrap_or(0),
                updated_at: r.try_get("updated_at").ok(),
            })),
            None => Ok(None),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::entities::ErrorCode;
    use crate::infrastructure::repositories::conversion_repo::tests::test_pool;

    #[tokio::test]
    #[ignore = "needs PostgreSQL"]
    async fn create_owned_skips_personal_workspace_and_enforces_limit() {
        let repo = PgWorkspaceRepository::new(test_pool().await);
        let owner = Uuid::new_v4().to_string();

        // The personal workspace is created whatever the limit, and not counted.
        repo.create_system_workspace(&owner).await.unwrap();
        let first = repo.create_owned(&Workspace::new("a".into(), "User".into()), &owner, Some(1)).await.unwrap();
        assert!(repo.get_membership(first.id, &owner).await.unwrap().unwrap().is_owner());
        assert_eq!(repo.get_owner_user_id(first.id).await.unwrap().as_deref(), Some(owner.as_str()));

        let err = repo.create_owned(&Workspace::new("b".into(), "User".into()), &owner, Some(1)).await.unwrap_err();
        assert_eq!(err.code, ErrorCode::UpgradeRequired);
        let err = repo.create_owned(&Workspace::new("c".into(), "User".into()), &owner, Some(0)).await.unwrap_err();
        assert_eq!(err.entitlement.unwrap().usage, Some(1));
        repo.create_owned(&Workspace::new("d".into(), "User".into()), &owner, None).await.unwrap();
    }

    #[tokio::test]
    #[ignore = "needs PostgreSQL"]
    async fn system_workspace_is_only_one_the_user_owns() {
        let repo = PgWorkspaceRepository::new(test_pool().await);
        let (alice, bob) = (Uuid::new_v4().to_string(), Uuid::new_v4().to_string());
        let alices = repo.create_system_workspace(&alice).await.unwrap();

        // A member of someone else's personal workspace has none of their own.
        repo.add_member(&UserWorkspace::new(bob.clone(), alices.id, "Member".into())).await.unwrap();
        assert!(repo.get_system_workspace(&bob).await.unwrap().is_none());

        // Once Bob owns one, that is the one returned, not Alice's.
        let bobs = repo.create_system_workspace(&bob).await.unwrap();
        assert_eq!(repo.get_system_workspace(&bob).await.unwrap().map(|w| w.id), Some(bobs.id));
        assert_eq!(repo.get_system_workspace(&alice).await.unwrap().map(|w| w.id), Some(alices.id));
    }

    #[tokio::test]
    #[ignore = "needs PostgreSQL"]
    async fn suspended_members_lose_access_but_still_see_the_workspace() {
        use crate::domain::entities::{EntitlementKey, EntitlementValue, Entitlements};
        use crate::domain::traits::PlanRepository;
        use crate::infrastructure::repositories::plan_repo::tests::insert_user;
        use crate::infrastructure::repositories::PgPlanRepository;
        use std::collections::BTreeMap;

        let pool = test_pool().await;
        let repo = PgWorkspaceRepository::new(pool.clone());
        let plans = PgPlanRepository::new(pool.clone());
        let owner = insert_user(&pool).await;
        let ws = repo.create_owned(&Workspace::new("w".into(), "User".into()), &owner, None).await.unwrap();
        let (first, second) = (insert_user(&pool).await, insert_user(&pool).await);
        repo.add_member(&UserWorkspace::new(first.clone(), ws.id, "Member".into())).await.unwrap();
        tokio::time::sleep(std::time::Duration::from_millis(5)).await;
        repo.add_member(&UserWorkspace::new(second.clone(), ws.id, "Admin".into())).await.unwrap();

        let one_member = BTreeMap::from([(EntitlementKey::WorkspaceMembers, EntitlementValue::Limit(Some(1)))]);
        let changes = plans.apply_suspensions(&owner, &Entitlements::resolve("t", &one_member, &BTreeMap::new())).await.unwrap();
        assert_eq!(changes.memberships.len(), 1);

        assert!(repo.user_has_access(ws.id, &first).await.unwrap(), "the earlier member stays");
        assert!(!repo.user_has_access(ws.id, &second).await.unwrap());
        assert!(repo.get_membership(ws.id, &second).await.unwrap().is_none());
        assert!(repo.is_membership_suspended(ws.id, &second).await.unwrap());
        let listed = repo.list_memberships_by_user(&second).await.unwrap();
        assert!(listed.iter().any(|m| m.workspace_id == ws.id && m.suspended_by_plan), "still listed, marked");
        assert!(repo.user_has_access(ws.id, &owner).await.unwrap(), "the Owner is never suspended");

        let unlimited = BTreeMap::from([(EntitlementKey::WorkspaceMembers, EntitlementValue::Limit(None))]);
        plans.apply_suspensions(&owner, &Entitlements::resolve("t", &unlimited, &BTreeMap::new())).await.unwrap();
        assert!(repo.user_has_access(ws.id, &second).await.unwrap());
    }

    #[tokio::test]
    #[ignore = "needs PostgreSQL"]
    async fn a_workspace_with_routes_is_not_deleted() {
        use crate::domain::entities::{BlockedReason, RouteStatus};
        use crate::domain::traits::RouteRepository;
        use crate::infrastructure::repositories::plan_repo::tests::{insert_user, owned_workspace};
        use crate::infrastructure::repositories::route_repo::tests::route_for;
        use crate::infrastructure::repositories::PgRouteRepository;

        let pool = test_pool().await;
        let (repo, routes) = (PgWorkspaceRepository::new(pool.clone()), PgRouteRepository::new(pool.clone()));
        let owner = insert_user(&pool).await;
        let ws = owned_workspace(&pool, &owner, "User").await;
        let mut blocked = route_for(&owner, ws, "main");
        blocked.status = RouteStatus::Blocked(BlockedReason::Unknown);
        let suspended = route_for(&owner, ws, "main");
        let main = [route_for(&owner, ws, "main"), blocked, suspended.clone()];
        let variant = route_for(&owner, ws, "b");
        for route in main.iter().chain([&variant]) {
            routes.create(route, None).await.unwrap();
        }
        sqlx::query("UPDATE routes SET suspended_by_plan = TRUE WHERE id = $1").bind(suspended.id).execute(&pool).await.unwrap();
        sqlx::query("INSERT INTO api_keys (id, workspace_id, user_id, name, secret_hash) VALUES ($1, $2, $3, 'k', $1)")
            .bind(&Uuid::new_v4().simple().to_string()[..16]).bind(ws).bind(&owner).execute(&pool).await.unwrap();
        let kept = || async {
            let keys: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM api_keys WHERE workspace_id = $1").bind(ws).fetch_one(&pool).await.unwrap();
            (repo.get_by_id(ws).await.unwrap().is_some(), repo.list_members(ws).await.unwrap().len(), keys)
        };

        let err = repo.delete(ws).await.unwrap_err();
        assert_eq!((err.code, err.message.as_str()), (ErrorCode::Conflict, "This workspace still has 3 routes. Move or delete them first."));
        assert_eq!(kept().await, (true, 1, 1));

        routes.delete(main[0].id).await.unwrap();
        routes.delete(main[1].id).await.unwrap();
        let err = repo.delete(ws).await.unwrap_err();
        assert_eq!(err.message, "This workspace still has 1 route. Move or delete it first.");

        // A variant isn't counted, but it can't be left behind either.
        routes.delete(main[2].id).await.unwrap();
        assert_eq!(repo.delete(ws).await.unwrap_err().code, ErrorCode::Conflict);
        assert_eq!(kept().await, (true, 1, 1));

        routes.delete(variant.id).await.unwrap();
        repo.delete(ws).await.unwrap();
        assert_eq!(kept().await, (false, 0, 0));
    }

    /// Whichever comes first, no route is left without its workspace.
    #[tokio::test]
    #[ignore = "needs PostgreSQL"]
    async fn a_route_created_during_the_deletion_keeps_the_workspace_or_is_refused() {
        use crate::domain::traits::RouteRepository;
        use crate::infrastructure::repositories::plan_repo::tests::{insert_user, owned_workspace};
        use crate::infrastructure::repositories::route_repo::tests::route_for;
        use crate::infrastructure::repositories::PgRouteRepository;

        let pool = test_pool().await;
        let (repo, routes) = (PgWorkspaceRepository::new(pool.clone()), PgRouteRepository::new(pool.clone()));
        let owner = insert_user(&pool).await;
        for _ in 0..20 {
            let ws = owned_workspace(&pool, &owner, "User").await;
            let route = route_for(&owner, ws, "main");
            let (created, deleted) = tokio::join!(routes.create(&route, None), repo.delete(ws));
            assert_ne!(created.is_ok(), deleted.is_ok(), "{created:?} {deleted:?}");
            let refusal = created.err().or(deleted.err()).unwrap();
            assert_eq!(refusal.code, ErrorCode::Conflict, "{refusal:?}");
        }
    }
}
