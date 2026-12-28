//! Accepted versions of the Terms, in PostgreSQL.

use async_trait::async_trait;
use sqlx::PgPool;

use crate::domain::entities::{ApiError, Result};
use crate::domain::traits::TermsRepository;

pub struct PgTermsRepository {
    pool: PgPool,
}

impl PgTermsRepository {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl TermsRepository for PgTermsRepository {
    async fn accepted_versions(&self, user_id: &str) -> Result<Vec<String>> {
        sqlx::query_scalar("SELECT version FROM terms_acceptances WHERE user_id = $1")
            .bind(user_id)
            .fetch_all(&self.pool)
            .await
            .map_err(|e| ApiError::internal(e.to_string()))
    }

    async fn accept(&self, user_id: &str, version: &str) -> Result<()> {
        sqlx::query("INSERT INTO terms_acceptances (user_id, version) VALUES ($1, $2) ON CONFLICT DO NOTHING")
            .bind(user_id)
            .bind(version)
            .execute(&self.pool)
            .await
            .map_err(|e| ApiError::internal(e.to_string()))?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::infrastructure::repositories::conversion_repo::tests::test_pool;
    use chrono::{DateTime, Utc};

    #[tokio::test]
    #[ignore = "needs PostgreSQL"]
    async fn the_first_acceptance_of_a_version_is_kept_and_others_are_added() {
        let pool = test_pool().await;
        let terms = PgTermsRepository::new(pool.clone());
        // Not in `users`: someone whose email is not known accepts too.
        let id = uuid::Uuid::new_v4().to_string();
        let accepted_at = |version: &'static str| {
            let (pool, id) = (pool.clone(), id.clone());
            async move {
                sqlx::query_scalar::<_, DateTime<Utc>>(
                    "SELECT accepted_at FROM terms_acceptances WHERE user_id = $1 AND version = $2",
                )
                .bind(id)
                .bind(version)
                .fetch_one(&pool)
                .await
                .unwrap()
            }
        };

        assert!(terms.accepted_versions(&id).await.unwrap().is_empty());
        terms.accept(&id, "2027-01-15").await.unwrap();
        let first = accepted_at("2027-01-15").await;

        terms.accept(&id, "2027-01-15").await.unwrap();
        terms.accept(&id, "2027-06-01").await.unwrap();
        assert_eq!(accepted_at("2027-01-15").await, first);
        let mut versions = terms.accepted_versions(&id).await.unwrap();
        versions.sort();
        assert_eq!(versions, ["2027-01-15", "2027-06-01"]);
        assert!(terms.accepted_versions("someone-else").await.unwrap().is_empty());
    }
}
