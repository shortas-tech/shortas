//! Local user directory repository implementation using SQLx.

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sqlx::{PgPool, Row};

use crate::domain::entities::{ApiError, Result, User};
use crate::domain::traits::UserRepository;

/// PostgreSQL user directory repository.
pub struct PgUserRepository {
    pool: PgPool,
}

impl PgUserRepository {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    fn map_row(row: &sqlx::postgres::PgRow) -> Result<User> {
        let id: String = row.try_get("id").map_err(|e| ApiError::internal(e.to_string()))?;
        let email: String = row.try_get("email").unwrap_or_default();
        let name: Option<String> = row.try_get("name").ok();
        let created_at: DateTime<Utc> = row.try_get("created_at").unwrap_or_else(|_| Utc::now());
        let updated_at: DateTime<Utc> = row.try_get("updated_at").unwrap_or_else(|_| Utc::now());

        Ok(User {
            id,
            email,
            name,
            created_at,
            updated_at,
            blocked_at: row.try_get("blocked_at").ok().flatten(),
            is_admin: row.try_get("is_admin").unwrap_or(false),
        })
    }
}

#[async_trait]
impl UserRepository for PgUserRepository {
    async fn upsert<'a>(&self, id: &str, email: &str, name: Option<&'a str>, is_admin: bool) -> Result<User> {
        sqlx::query(
            r#"
            INSERT INTO users (id, email, name, plan_id, is_admin, created_at, updated_at)
            VALUES ($1, $2, $3, (SELECT id FROM plans WHERE is_default), $4, NOW(), NOW())
            -- The plan is set only on first sight; later upserts keep it.
            ON CONFLICT (id) DO UPDATE
                SET email = EXCLUDED.email,
                    name = EXCLUDED.name,
                    is_admin = EXCLUDED.is_admin,
                    updated_at = NOW()
            "#,
        )
        .bind(id)
        .bind(email)
        .bind(name)
        .bind(is_admin)
        .execute(&self.pool)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;

        self.get_by_id(id)
            .await?
            .ok_or_else(|| ApiError::internal("Failed to retrieve upserted user"))
    }

    async fn get_by_id(&self, id: &str) -> Result<Option<User>> {
        let row = sqlx::query("SELECT * FROM users WHERE id = $1")
            .bind(id)
            .fetch_optional(&self.pool)
            .await
            .map_err(|e| ApiError::internal(e.to_string()))?;

        match row {
            Some(r) => Ok(Some(Self::map_row(&r)?)),
            None => Ok(None),
        }
    }

    async fn get_by_email(&self, email: &str) -> Result<Option<User>> {
        let row = sqlx::query("SELECT * FROM users WHERE LOWER(email) = LOWER($1)")
            .bind(email)
            .fetch_optional(&self.pool)
            .await
            .map_err(|e| ApiError::internal(e.to_string()))?;

        match row {
            Some(r) => Ok(Some(Self::map_row(&r)?)),
            None => Ok(None),
        }
    }

    async fn search_by_email(&self, query: &str, limit: i32) -> Result<Vec<User>> {
        let pattern = format!("%{}%", query.replace('%', "\\%").replace('_', "\\_"));

        let rows = sqlx::query(
            r#"
            SELECT * FROM users
            WHERE email ILIKE $1
            ORDER BY email
            LIMIT $2
            "#,
        )
        .bind(pattern)
        .bind(limit)
        .fetch_all(&self.pool)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;

        Ok(rows.iter().filter_map(|r| Self::map_row(r).ok()).collect())
    }

    async fn is_blocked(&self, id: &str) -> Result<bool> {
        let blocked: Option<bool> = sqlx::query_scalar("SELECT blocked_at IS NOT NULL FROM users WHERE id = $1")
            .bind(id)
            .fetch_optional(&self.pool)
            .await
            .map_err(|e| ApiError::internal(e.to_string()))?;
        Ok(blocked.unwrap_or(false))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::traits::PlanRepository;
    use crate::infrastructure::repositories::conversion_repo::tests::test_pool;
    use crate::infrastructure::repositories::PgPlanRepository;

    #[tokio::test]
    #[ignore = "needs PostgreSQL"]
    async fn first_upsert_assigns_default_plan_and_later_upserts_keep_it() {
        let pool = test_pool().await;
        let users = PgUserRepository::new(pool.clone());
        let plans = PgPlanRepository::new(pool.clone());
        let id = uuid::Uuid::new_v4().to_string();
        let email = format!("{id}@example.test");
        let _guard = crate::infrastructure::repositories::plan_repo::tests::DEFAULT_PLAN.read().await;

        users.upsert(&id, &email, None, false).await.unwrap();
        let assigned = plans.user_plan(&id).await.unwrap().unwrap().plan;
        assert!(assigned.is_default);

        let other = plans.list().await.unwrap().into_iter().find(|p| p.key == "pro").unwrap();
        plans.set_user_plan(&id, other.id, &crate::domain::entities::Actor::new("admin", None)).await.unwrap();
        users.upsert(&id, &email, Some("Renamed"), false).await.unwrap();
        assert_eq!(plans.user_plan(&id).await.unwrap().unwrap().plan.id, other.id);
    }

    #[tokio::test]
    #[ignore = "needs PostgreSQL"]
    async fn upsert_records_the_admin_role_and_blocks_are_read_back() {
        let pool = test_pool().await;
        let users = PgUserRepository::new(pool.clone());
        let id = uuid::Uuid::new_v4().to_string();
        let email = format!("{id}@example.test");
        let _guard = crate::infrastructure::repositories::plan_repo::tests::DEFAULT_PLAN.read().await;

        assert!(users.upsert(&id, &email, None, true).await.unwrap().is_admin);
        assert!(!users.upsert(&id, &email, None, false).await.unwrap().is_admin, "a role taken away is forgotten");

        assert!(!users.is_blocked(&id).await.unwrap());
        assert!(!users.is_blocked("nobody").await.unwrap());
        sqlx::query("UPDATE users SET blocked_at = NOW() WHERE id = $1").bind(&id).execute(&pool).await.unwrap();
        assert!(users.is_blocked(&id).await.unwrap());
        assert!(users.get_by_id(&id).await.unwrap().unwrap().blocked_at.is_some());
    }
}
