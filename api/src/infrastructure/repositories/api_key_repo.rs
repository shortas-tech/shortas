//! API keys in PostgreSQL.

use async_trait::async_trait;
use chrono::{DateTime, Duration, Utc};
use sqlx::postgres::PgRow;
use sqlx::{PgPool, Row};
use uuid::Uuid;

use crate::domain::entities::{ApiError, ApiKey, Result, MAX_KEYS};
use crate::domain::traits::{ApiKeyRepository, ListedApiKey};

/// How exact the time of the last use is.
const TOUCH_MINUTES: i64 = 5;

pub struct PgApiKeyRepository {
    pool: PgPool,
}

fn db_err(e: sqlx::Error) -> ApiError {
    ApiError::internal(e.to_string())
}

fn map_row(row: &PgRow) -> Result<ApiKey> {
    let previous_hash: Option<String> = row.try_get("previous_secret_hash").map_err(db_err)?;
    let previous_until: Option<DateTime<Utc>> = row.try_get("previous_expires_at").map_err(db_err)?;
    Ok(ApiKey {
        id: row.try_get("id").map_err(db_err)?,
        workspace_id: row.try_get("workspace_id").map_err(db_err)?,
        user_id: row.try_get("user_id").map_err(db_err)?,
        name: row.try_get("name").map_err(db_err)?,
        can_write: row.try_get("can_write").map_err(db_err)?,
        secret_hash: row.try_get("secret_hash").map_err(db_err)?,
        previous: previous_hash.zip(previous_until),
        created_at: row.try_get("created_at").map_err(db_err)?,
        expires_at: row.try_get("expires_at").map_err(db_err)?,
        last_used_at: row.try_get("last_used_at").map_err(db_err)?,
    })
}

impl PgApiKeyRepository {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl ApiKeyRepository for PgApiKeyRepository {
    async fn create(&self, key: &ApiKey) -> Result<()> {
        let mut tx = self.pool.begin().await.map_err(db_err)?;
        // The lock makes two creations at once count one after the other, and
        // a removal from the workspace wait, which then deletes this key too.
        sqlx::query(
            "SELECT 1 FROM user_workspaces WHERE workspace_id = $1 AND user_id = $2 AND NOT suspended_by_plan FOR UPDATE",
        )
        .bind(key.workspace_id)
        .bind(&key.user_id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(db_err)?
        .ok_or_else(ApiError::forbidden)?;
        let active: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM api_keys \
             WHERE workspace_id = $1 AND user_id = $2 AND (expires_at IS NULL OR expires_at > $3)",
        )
        .bind(key.workspace_id)
        .bind(&key.user_id)
        .bind(key.created_at)
        .fetch_one(&mut *tx)
        .await
        .map_err(db_err)?;
        if active >= MAX_KEYS {
            return Err(ApiError::conflict(format!(
                "You have {MAX_KEYS} keys in this workspace, which is the most. Revoke one first."
            )));
        }
        sqlx::query(
            "INSERT INTO api_keys (id, workspace_id, user_id, name, can_write, secret_hash, created_at, expires_at) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
        )
        .bind(&key.id)
        .bind(key.workspace_id)
        .bind(&key.user_id)
        .bind(&key.name)
        .bind(key.can_write)
        .bind(&key.secret_hash)
        .bind(key.created_at)
        .bind(key.expires_at)
        .execute(&mut *tx)
        .await
        .map_err(db_err)?;
        tx.commit().await.map_err(db_err)
    }

    async fn get(&self, id: &str) -> Result<Option<ApiKey>> {
        let row = sqlx::query("SELECT * FROM api_keys WHERE id = $1")
            .bind(id)
            .fetch_optional(&self.pool)
            .await
            .map_err(db_err)?;
        row.as_ref().map(map_row).transpose()
    }

    async fn list<'a>(&self, workspace_id: Uuid, user_id: Option<&'a str>) -> Result<Vec<ListedApiKey>> {
        let rows = sqlx::query(
            "SELECT k.*, u.email AS creator_email, u.name AS creator_name \
             FROM api_keys k LEFT JOIN users u ON u.id = k.user_id \
             WHERE k.workspace_id = $1 AND ($2::text IS NULL OR k.user_id = $2) \
             ORDER BY k.created_at DESC, k.id",
        )
        .bind(workspace_id)
        .bind(user_id)
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)?;
        rows.iter()
            .map(|row| {
                Ok(ListedApiKey {
                    key: map_row(row)?,
                    creator_email: row.try_get("creator_email").map_err(db_err)?,
                    creator_name: row.try_get("creator_name").map_err(db_err)?,
                })
            })
            .collect()
    }

    async fn save_rotation(&self, key: &ApiKey, old_hash: &str) -> Result<bool> {
        let (hash, until) = key.previous.clone().unzip();
        let done = sqlx::query(
            "UPDATE api_keys SET secret_hash = $2, previous_secret_hash = $3, previous_expires_at = $4 \
             WHERE id = $1 AND secret_hash = $5",
        )
        .bind(&key.id)
        .bind(&key.secret_hash)
        .bind(hash)
        .bind(until)
        .bind(old_hash)
        .execute(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(done.rows_affected() == 1)
    }

    async fn delete(&self, id: &str) -> Result<()> {
        sqlx::query("DELETE FROM api_keys WHERE id = $1").bind(id).execute(&self.pool).await.map_err(db_err)?;
        Ok(())
    }

    async fn touch(&self, id: &str, now: DateTime<Utc>) -> Result<()> {
        sqlx::query("UPDATE api_keys SET last_used_at = $2 WHERE id = $1 AND (last_used_at IS NULL OR last_used_at < $3)")
            .bind(id)
            .bind(now)
            .bind(now - Duration::minutes(TOUCH_MINUTES))
            .execute(&self.pool)
            .await
            .map_err(db_err)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::entities::api_key::tests::new_key;
    use crate::domain::entities::{ErrorCode, NewApiKey, UserWorkspace};
    use crate::domain::traits::WorkspaceRepository;
    use crate::infrastructure::repositories::conversion_repo::tests::{insert_workspace, test_pool};
    use crate::infrastructure::repositories::PgWorkspaceRepository;

    /// A workspace with `user` in it.
    async fn joined(pool: &PgPool, user: &str) -> Uuid {
        let workspace = insert_workspace(pool).await;
        join(pool, workspace, user).await;
        workspace
    }

    async fn join(pool: &PgPool, workspace: Uuid, user: &str) {
        let membership = UserWorkspace::new(user.into(), workspace, "Admin".into());
        PgWorkspaceRepository::new(pool.clone()).add_member(&membership).await.unwrap();
    }

    fn user() -> String {
        format!("u-{}", Uuid::new_v4())
    }

    async fn stored(repo: &PgApiKeyRepository, workspace: Uuid, user: &str, new: NewApiKey) -> Result<(ApiKey, String)> {
        let (key, full) = ApiKey::create(workspace, user, new, Utc::now()).unwrap();
        repo.create(&key).await?;
        Ok((key, full))
    }

    #[tokio::test]
    #[ignore = "needs PostgreSQL"]
    async fn a_stored_key_works_and_is_not_in_clear() {
        let pool = test_pool().await;
        let repo = PgApiKeyRepository::new(pool.clone());
        let me = user();
        let workspace = joined(&pool, &me).await;
        let expires_at = Some(Utc::now() + Duration::days(1));
        let (key, full) = stored(&repo, workspace, &me, NewApiKey { expires_at, ..new_key("n", true) }).await.unwrap();

        let read = repo.get(&key.id).await.unwrap().unwrap();
        assert!(read.accepts(&full, Utc::now()) && read.can_write);
        assert_eq!((read.user_id.as_str(), read.workspace_id, read.name.as_str()), (me.as_str(), workspace, "n"));
        let row: String =
            sqlx::query_scalar("SELECT k::text FROM api_keys k WHERE id = $1").bind(&key.id).fetch_one(&pool).await.unwrap();
        assert!(!row.contains(full.rsplit('_').next().unwrap()), "{row}");
        assert!(repo.get("missing").await.unwrap().is_none());
    }

    #[tokio::test]
    #[ignore = "needs PostgreSQL"]
    async fn rotations_are_stored_and_a_second_one_at_once_is_refused() {
        let pool = test_pool().await;
        let repo = PgApiKeyRepository::new(pool.clone());
        let me = user();
        let workspace = joined(&pool, &me).await;
        let (key, first) = stored(&repo, workspace, &me, new_key("n", true)).await.unwrap();
        let old_hash = key.secret_hash.clone();

        let (mut a, mut b) = (key.clone(), key);
        let second = a.rotate(true, Utc::now()).unwrap();
        let lost = b.rotate(true, Utc::now()).unwrap();
        assert!(repo.save_rotation(&a, &old_hash).await.unwrap());
        assert!(!repo.save_rotation(&b, &old_hash).await.unwrap());
        let read = repo.get(&a.id).await.unwrap().unwrap();
        let now = Utc::now();
        assert!(read.accepts(&first, now) && read.accepts(&second, now) && !read.accepts(&lost, now));

        let hash = a.secret_hash.clone();
        let third = a.rotate(false, now).unwrap();
        assert!(repo.save_rotation(&a, &hash).await.unwrap());
        let read = repo.get(&a.id).await.unwrap().unwrap();
        assert!(!read.accepts(&first, now) && !read.accepts(&second, now) && read.accepts(&third, now));
    }

    #[tokio::test]
    #[ignore = "needs PostgreSQL"]
    async fn the_last_place_is_given_once_and_expired_keys_take_none() {
        let pool = test_pool().await;
        let repo = PgApiKeyRepository::new(pool.clone());
        let me = user();
        let workspace = joined(&pool, &me).await;
        let elsewhere = joined(&pool, &me).await;
        for i in 0..MAX_KEYS - 1 {
            stored(&repo, workspace, &me, new_key(&i.to_string(), false)).await.unwrap();
        }
        let expires_at = Some(Utc::now() + Duration::hours(1));
        let (expired, _) = stored(&repo, workspace, &me, NewApiKey { expires_at, ..new_key("old", false) }).await.unwrap();
        assert_eq!(stored(&repo, workspace, &me, new_key("x", false)).await.unwrap_err().code, ErrorCode::Conflict);
        sqlx::query("UPDATE api_keys SET expires_at = NOW() - INTERVAL '1 hour' WHERE id = $1")
            .bind(&expired.id).execute(&pool).await.unwrap();

        let (a, b) = tokio::join!(
            stored(&repo, workspace, &me, new_key("a", false)),
            stored(&repo, workspace, &me, new_key("b", false))
        );
        assert_eq!([a.is_ok(), b.is_ok()].into_iter().filter(|ok| *ok).count(), 1);
        stored(&repo, elsewhere, &me, new_key("other workspace", false)).await.unwrap();
    }

    #[tokio::test]
    #[ignore = "needs PostgreSQL"]
    async fn keys_go_with_the_membership_and_the_workspace() {
        let pool = test_pool().await;
        let repo = PgApiKeyRepository::new(pool.clone());
        let workspaces = PgWorkspaceRepository::new(pool.clone());
        let (me, colleague) = (user(), user());
        let workspace = joined(&pool, &me).await;
        let elsewhere = joined(&pool, &me).await;
        join(&pool, workspace, &colleague).await;
        let (mine, _) = stored(&repo, workspace, &me, new_key("mine", true)).await.unwrap();
        let (kept, _) = stored(&repo, elsewhere, &me, new_key("kept", true)).await.unwrap();
        let (theirs, _) = stored(&repo, workspace, &colleague, new_key("theirs", true)).await.unwrap();

        workspaces.remove_member(workspace, &me).await.unwrap();
        join(&pool, workspace, &me).await;
        assert!(repo.get(&mine.id).await.unwrap().is_none(), "joining again does not bring it back");
        assert!(repo.get(&kept.id).await.unwrap().is_some() && repo.get(&theirs.id).await.unwrap().is_some());

        workspaces.delete(workspace).await.unwrap();
        assert!(repo.get(&theirs.id).await.unwrap().is_none());
        let outsider = stored(&repo, elsewhere, &colleague, new_key("x", false)).await.unwrap_err();
        assert_eq!(outsider.code, ErrorCode::Forbidden);
    }

    #[tokio::test]
    #[ignore = "needs PostgreSQL"]
    async fn lists_say_who_created_a_key_and_when_it_was_used() {
        let pool = test_pool().await;
        let repo = PgApiKeyRepository::new(pool.clone());
        let (me, colleague) = (user(), user());
        let workspace = joined(&pool, &me).await;
        join(&pool, workspace, &colleague).await;
        sqlx::query("INSERT INTO users (id, email, name, plan_id) VALUES ($1, $2, 'Me', (SELECT id FROM plans WHERE key = 'free'))")
            .bind(&me).bind(format!("{me}@example.com")).execute(&pool).await.unwrap();
        let (mine, _) = stored(&repo, workspace, &me, new_key("mine", true)).await.unwrap();
        stored(&repo, workspace, &colleague, new_key("theirs", true)).await.unwrap();

        let names = |keys: Vec<ListedApiKey>| keys.into_iter().map(|k| (k.key.name, k.creator_name)).collect::<Vec<_>>();
        let all = names(repo.list(workspace, None).await.unwrap());
        assert_eq!(all, [("theirs".into(), None), ("mine".into(), Some("Me".into()))]);
        assert_eq!(names(repo.list(workspace, Some(&me)).await.unwrap()).len(), 1);

        let used = || async { repo.get(&mine.id).await.unwrap().unwrap().last_used_at.map(|t| t.timestamp()) };
        let now = Utc::now();
        assert_eq!(used().await, None);
        repo.touch(&mine.id, now).await.unwrap();
        repo.touch(&mine.id, now + Duration::minutes(4)).await.unwrap();
        assert_eq!(used().await, Some(now.timestamp()), "noted at most every 5 minutes");
        repo.touch(&mine.id, now + Duration::minutes(6)).await.unwrap();
        assert_eq!(used().await, Some((now + Duration::minutes(6)).timestamp()));

        repo.delete(&mine.id).await.unwrap();
        assert!(repo.get(&mine.id).await.unwrap().is_none());
    }
}
