//! Domain repository implementation using SQLx.

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sqlx::{PgPool, Row};
use uuid::Uuid;

use super::plan_limits;
use crate::domain::entities::{ApiError, CertificateReport, DomainVerificationStatus, EntitlementKey, Result, RouteDomain};
use crate::domain::traits::{DomainRepository, PaginatedResult};

/// PostgreSQL domain repository.
pub struct PgDomainRepository {
    pool: PgPool,
}

impl PgDomainRepository {
    /// `limit` is `Some` for a user's own domain: the owner's
    /// `custom_domains` limit, checked under the owner's lock.
    async fn insert(&self, domain: &RouteDomain, limit: Option<Option<u64>>) -> Result<RouteDomain> {
        let mut tx = self.pool.begin().await.map_err(|e| ApiError::internal(e.to_string()))?;

        if let Some(limit) = limit {
            plan_limits::lock(&mut tx, &plan_limits::owner_lock(&domain.owner_id)).await?;
            let used: i64 = sqlx::query_scalar(
                "SELECT COUNT(*) FROM route_domains WHERE owner_id = $1 AND NOT is_shared",
            )
            .bind(&domain.owner_id)
            .fetch_one(&mut *tx)
            .await
            .map_err(|e| ApiError::internal(e.to_string()))?;
            plan_limits::check(EntitlementKey::CustomDomains, limit, used)?;
        }
        sqlx::query(
            r#"
            INSERT INTO route_domains (id, name, owner_id, is_shared, verification_status,
                verification_reason, custom_index_url, custom_not_found_url, txt_challenge_value,
                created_at, updated_at)
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)
            "#,
        )
        .bind(domain.id)
        .bind(&domain.name)
        .bind(&domain.owner_id)
        .bind(domain.is_shared)
        .bind(domain.verification_status.as_str())
        .bind(&domain.verification_reason)
        .bind(&domain.custom_index_url)
        .bind(&domain.custom_not_found_url)
        .bind(&domain.txt_challenge_value)
        .bind(Utc::now())
        .bind(Utc::now())
        .execute(&mut *tx)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;

        // Seed the stats row so route_repo's plain `UPDATE domain_stats ...`
        // (no upsert, see route_repo.rs) always has a row to increment.
        sqlx::query("INSERT INTO domain_stats (domain_id, route_count, updated_at) VALUES ($1, 0, NOW())")
            .bind(domain.id)
            .execute(&mut *tx)
            .await
            .map_err(|e| ApiError::internal(e.to_string()))?;

        tx.commit().await.map_err(|e| ApiError::internal(e.to_string()))?;

        self.get_by_id(domain.id)
            .await?
            .ok_or_else(|| ApiError::internal("Failed to retrieve created domain"))
    }

    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    fn map_row(row: &sqlx::postgres::PgRow) -> Result<RouteDomain> {
        let id: Uuid = row.try_get("id").map_err(|e| ApiError::internal(e.to_string()))?;
        let name: String = row.try_get("name").unwrap_or_default();
        let owner_id: String = row.try_get("owner_id").unwrap_or_default();
        let is_shared: bool = row.try_get("is_shared").unwrap_or(false);
        let status_str: String = row
            .try_get("verification_status")
            .unwrap_or_else(|_| "Pending".to_string());
        let reason: String = row
            .try_get("verification_reason")
            .unwrap_or_else(|_| "not_checked".to_string());
        let last_check: Option<DateTime<Utc>> = row.try_get("last_verification_check").ok();
        let next_check: Option<DateTime<Utc>> = row.try_get("next_verification_check").ok();
        let custom_index: Option<String> = row.try_get("custom_index_url").ok();
        let custom_404: Option<String> = row.try_get("custom_not_found_url").ok();
        let txt_challenge_value: Option<String> = row.try_get("txt_challenge_value").ok().flatten();
        let created_at: Option<DateTime<Utc>> = row.try_get("created_at").ok();
        let updated_at: Option<DateTime<Utc>> = row.try_get("updated_at").ok();

        Ok(RouteDomain {
            id,
            name,
            owner_id,
            is_shared,
            verification_status: DomainVerificationStatus::from_str(&status_str),
            verification_reason: reason,
            last_verification_check: last_check,
            next_verification_check: next_check,
            certificate_expires_at: row.try_get("certificate_expires_at").ok().flatten(),
            certificate_failed_at: row.try_get("certificate_failed_at").ok().flatten(),
            custom_index_url: custom_index,
            custom_not_found_url: custom_404,
            dns_config: None,
            txt_challenge_value,
            created_at,
            updated_at,
            suspended_by_plan: row.try_get("suspended_by_plan").unwrap_or(false),
        })
    }
}

#[async_trait]
impl DomainRepository for PgDomainRepository {
    async fn get_by_id(&self, id: Uuid) -> Result<Option<RouteDomain>> {
        let row = sqlx::query("SELECT * FROM route_domains WHERE id = $1")
            .bind(id)
            .fetch_optional(&self.pool)
            .await
            .map_err(|e| ApiError::internal(e.to_string()))?;

        match row {
            Some(r) => Ok(Some(Self::map_row(&r)?)),
            None => Ok(None),
        }
    }

    async fn get_by_ids(&self, ids: &[Uuid]) -> Result<Vec<RouteDomain>> {
        if ids.is_empty() {
            return Ok(Vec::new());
        }

        let rows = sqlx::query("SELECT * FROM route_domains WHERE id = ANY($1)")
            .bind(ids)
            .fetch_all(&self.pool)
            .await
            .map_err(|e| ApiError::internal(e.to_string()))?;

        Ok(rows.iter().filter_map(|r| Self::map_row(r).ok()).collect())
    }

    async fn get_by_name(&self, name: &str) -> Result<Option<RouteDomain>> {
        let row = sqlx::query("SELECT * FROM route_domains WHERE LOWER(name) = LOWER($1)")
            .bind(name)
            .fetch_optional(&self.pool)
            .await
            .map_err(|e| ApiError::internal(e.to_string()))?;

        match row {
            Some(r) => Ok(Some(Self::map_row(&r)?)),
            None => Ok(None),
        }
    }

    async fn list_by_owner(&self, owner_id: &str) -> Result<Vec<RouteDomain>> {
        let rows = sqlx::query("SELECT * FROM route_domains WHERE owner_id = $1 ORDER BY name")
            .bind(owner_id)
            .fetch_all(&self.pool)
            .await
            .map_err(|e| ApiError::internal(e.to_string()))?;

        Ok(rows.iter().filter_map(|r| Self::map_row(r).ok()).collect())
    }

    async fn list_shared(&self) -> Result<Vec<RouteDomain>> {
        let rows = sqlx::query("SELECT * FROM route_domains WHERE is_shared = true ORDER BY name")
            .fetch_all(&self.pool)
            .await
            .map_err(|e| ApiError::internal(e.to_string()))?;

        Ok(rows.iter().filter_map(|r| Self::map_row(r).ok()).collect())
    }

    async fn list_accessible<'a>(
        &self,
        user_id: &str,
        page: i32,
        page_size: i32,
        search: Option<&'a str>,
    ) -> Result<PaginatedResult<RouteDomain>> {
        // Return user's own domains only - frontend combines this with
        // /domains/shared for the full list. Filtering/pagination both
        // happen in SQL now rather than after fetching every owned domain.
        let offset = (page - 1) * page_size;
        let search_pattern = search.map(|s| format!("%{}%", s));

        let count_row = sqlx::query(
            "SELECT COUNT(*) as count FROM route_domains WHERE owner_id = $1 AND ($2::text IS NULL OR name ILIKE $2)",
        )
        .bind(user_id)
        .bind(&search_pattern)
        .fetch_one(&self.pool)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;
        let total_count: i64 = count_row.try_get("count").unwrap_or(0);

        let rows = sqlx::query(
            r#"
            SELECT * FROM route_domains
            WHERE owner_id = $1 AND ($2::text IS NULL OR name ILIKE $2)
            ORDER BY name
            LIMIT $3 OFFSET $4
            "#,
        )
        .bind(user_id)
        .bind(&search_pattern)
        .bind(page_size)
        .bind(offset)
        .fetch_all(&self.pool)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;

        let domains: Vec<RouteDomain> = rows.iter().filter_map(|r| Self::map_row(r).ok()).collect();
        Ok(PaginatedResult::new(domains, total_count, page, page_size))
    }

    async fn count_unverified_by_owner(&self, owner_id: &str) -> Result<i64> {
        let row = sqlx::query(
            "SELECT COUNT(*) as count FROM route_domains WHERE owner_id = $1 AND verification_status != 'Verified'",
        )
        .bind(owner_id)
        .fetch_one(&self.pool)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;

        Ok(row.try_get::<i64, _>("count").unwrap_or(0))
    }

    async fn list_unverified_by_owner(&self, owner_id: &str, limit: i32) -> Result<Vec<RouteDomain>> {
        let rows = sqlx::query(
            r#"
            SELECT * FROM route_domains
            WHERE owner_id = $1 AND verification_status != 'Verified'
            ORDER BY created_at DESC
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

    async fn create(&self, domain: &RouteDomain) -> Result<RouteDomain> {
        self.insert(domain, None).await
    }

    async fn create_limited(&self, domain: &RouteDomain, limit: Option<u64>) -> Result<RouteDomain> {
        self.insert(domain, Some(limit)).await
    }

    async fn update(&self, domain: &RouteDomain) -> Result<RouteDomain> {
        // txt_challenge_value is deliberately not updated: it is fixed when
        // the domain is created.
        sqlx::query(
            r#"
            UPDATE route_domains
            SET is_shared = $2, verification_status = $3, verification_reason = $4,
                custom_index_url = $5, custom_not_found_url = $6, updated_at = NOW()
            WHERE id = $1
            "#,
        )
        .bind(domain.id)
        .bind(domain.is_shared)
        .bind(domain.verification_status.as_str())
        .bind(&domain.verification_reason)
        .bind(&domain.custom_index_url)
        .bind(&domain.custom_not_found_url)
        .execute(&self.pool)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;

        self.get_by_id(domain.id)
            .await?
            .ok_or_else(|| ApiError::internal("Failed to retrieve updated domain"))
    }

    async fn delete(&self, id: Uuid) -> Result<()> {
        let mut tx = self.pool.begin().await.map_err(|e| ApiError::internal(e.to_string()))?;

        // Deleting the domain cascades (DB-level FK) straight through
        // routes -> route_properties -> domain_stats, without going
        // through route_repo's delete(). Precompute what's about to disappear
        // here so workspace_stats stays accurate.
        let rows = sqlx::query(
            r#"
            SELECT p.workspace_id, r.status, COUNT(*) as cnt
            FROM routes r
            JOIN route_properties p ON p.route_id = r.id
            WHERE r.domain_id = $1 AND r.switch = 'main'
            GROUP BY p.workspace_id, r.status
            "#,
        )
        .bind(id)
        .fetch_all(&mut *tx)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;

        for row in &rows {
            let workspace_id: Uuid = row.try_get("workspace_id").map_err(|e| ApiError::internal(e.to_string()))?;
            let status: String = row.try_get("status").unwrap_or_default();
            let cnt: i64 = row.try_get("cnt").unwrap_or(0);
            let is_active = status == "Active";

            sqlx::query(
                r#"
                UPDATE workspace_stats
                SET route_count = route_count - $2,
                    active_route_count = active_route_count - CASE WHEN $3 THEN $2 ELSE 0 END,
                    blocked_route_count = blocked_route_count - CASE WHEN $3 THEN 0 ELSE $2 END,
                    updated_at = NOW()
                WHERE workspace_id = $1
                "#,
            )
            .bind(workspace_id)
            .bind(cnt)
            .bind(is_active)
            .execute(&mut *tx)
            .await
            .map_err(|e| ApiError::internal(e.to_string()))?;
        }

        sqlx::query("DELETE FROM route_domains WHERE id = $1")
            .bind(id)
            .execute(&mut *tx)
            .await
            .map_err(|e| ApiError::internal(e.to_string()))?;

        tx.commit().await.map_err(|e| ApiError::internal(e.to_string()))?;

        Ok(())
    }

    async fn name_exists(&self, name: &str) -> Result<bool> {
        let row = sqlx::query(
            "SELECT EXISTS(SELECT 1 FROM route_domains WHERE LOWER(name) = LOWER($1)) as exists",
        )
        .bind(name)
        .fetch_one(&self.pool)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;

        Ok(row.try_get::<bool, _>("exists").unwrap_or(false))
    }

    async fn get_pending_verification(&self, limit: i32) -> Result<Vec<RouteDomain>> {
        let rows = sqlx::query(
            r#"
            SELECT * FROM route_domains
            WHERE verification_status = 'Pending'
              AND (next_verification_check IS NULL OR next_verification_check <= NOW())
            ORDER BY created_at
            LIMIT $1
            "#,
        )
        .bind(limit)
        .fetch_all(&self.pool)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;

        Ok(rows.iter().filter_map(|r| Self::map_row(r).ok()).collect())
    }

    async fn update_verification_status(&self, id: Uuid, status: &str, reason: &str, next_check: Option<DateTime<Utc>>) -> Result<()> {
        sqlx::query(
            r#"
            UPDATE route_domains
            SET verification_status = $2, verification_reason = $3,
                last_verification_check = NOW(), next_verification_check = $4, updated_at = NOW()
            -- Shared domains are trusted by configuration and may lack the
            -- TXT record, so a failed check doesn't take them away.
            WHERE id = $1 AND (NOT is_shared OR $2 = 'Verified')
            "#,
        )
        .bind(id)
        .bind(status)
        .bind(reason)
        .bind(next_check)
        .execute(&self.pool)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;

        Ok(())
    }

    async fn apply_certificate_report(&self, name: &str, report: CertificateReport) -> Result<()> {
        let query = match report {
            CertificateReport::Issued { expires_at } => sqlx::query(
                "UPDATE route_domains SET certificate_expires_at = $2, certificate_failed_at = NULL WHERE LOWER(name) = LOWER($1)",
            )
            .bind(name)
            .bind(expires_at),
            CertificateReport::Failed => {
                sqlx::query("UPDATE route_domains SET certificate_failed_at = NOW() WHERE LOWER(name) = LOWER($1)").bind(name)
            }
        };
        query.execute(&self.pool).await.map_err(|e| ApiError::internal(e.to_string()))?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::entities::ErrorCode;
    use crate::infrastructure::repositories::conversion_repo::tests::test_pool;

    fn domain(owner: &str, shared: bool) -> RouteDomain {
        RouteDomain { is_shared: shared, ..RouteDomain::new(format!("{}.test", Uuid::new_v4()), owner.into()) }
    }

    #[tokio::test]
    #[ignore = "needs PostgreSQL"]
    async fn round_trips_txt_challenge_value_and_keeps_it_on_update() {
        let repo = PgDomainRepository::new(test_pool().await);
        let mut domain = RouteDomain::new(format!("{}.example.com", Uuid::new_v4()), "owner".into());
        domain.txt_challenge_value = Some("shortas-verify=0123456789abcdef0123456789abcdef".into());

        let created = repo.create(&domain).await.unwrap();
        assert_eq!(created.txt_challenge_value, domain.txt_challenge_value);

        let mut changed = created.clone();
        changed.txt_challenge_value = Some("shortas-verify=ffffffffffffffffffffffffffffffff".into());
        changed.verification_reason = "txt_record_valid".into();
        let updated = repo.update(&changed).await.unwrap();
        assert_eq!(updated.txt_challenge_value, domain.txt_challenge_value);
        assert_eq!(updated.verification_reason, "txt_record_valid");

        repo.delete(created.id).await.unwrap();
    }

    #[tokio::test]
    #[ignore = "needs PostgreSQL"]
    async fn domain_without_txt_challenge_value_reads_as_none() {
        let repo = PgDomainRepository::new(test_pool().await);
        let domain = RouteDomain::new(format!("{}.example.com", Uuid::new_v4()), "owner".into());

        let created = repo.create(&domain).await.unwrap();
        assert_eq!(created.txt_challenge_value, None);

        repo.delete(created.id).await.unwrap();
    }

    #[tokio::test]
    #[ignore = "needs PostgreSQL"]
    async fn a_check_stores_when_the_next_one_is_due() {
        let repo = PgDomainRepository::new(test_pool().await);
        let id = repo.create(&domain("owner", false)).await.unwrap().id;
        let due = DateTime::from_timestamp_millis(1_700_000_300_000);
        repo.update_verification_status(id, "Failed", "txt_record_missing", due).await.unwrap();
        let stored = repo.get_by_id(id).await.unwrap().unwrap();
        assert_eq!((stored.verification_reason.as_str(), stored.next_verification_check), ("txt_record_missing", due));
        repo.update_verification_status(id, "Verified", "a_record_valid", None).await.unwrap();
        let stored = repo.get_by_id(id).await.unwrap().unwrap();
        assert!(stored.is_verified() && stored.next_verification_check.is_none(), "an earlier time does not stay");
        repo.delete(id).await.unwrap();
    }

    #[tokio::test]
    #[ignore = "needs PostgreSQL"]
    async fn certificate_reports_are_stored_by_name() {
        let repo = PgDomainRepository::new(test_pool().await);
        let reported = repo.create(&domain("owner", false)).await.unwrap();
        let other = repo.create(&domain("owner", false)).await.unwrap();
        let read = |id| {
            let repo = &repo;
            async move {
                let d = repo.get_by_id(id).await.unwrap().unwrap();
                (d.certificate_expires_at, d.certificate_failed_at.is_some())
            }
        };
        assert_eq!(read(reported.id).await, (None, false));

        repo.apply_certificate_report(&reported.name, CertificateReport::Failed).await.unwrap();
        assert_eq!(read(reported.id).await, (None, true));

        let expires_at = DateTime::from_timestamp_millis(1_900_000_000_000).unwrap();
        let issued = CertificateReport::Issued { expires_at };
        repo.apply_certificate_report(&reported.name.to_uppercase(), issued).await.unwrap();
        assert_eq!(read(reported.id).await, (Some(expires_at), false), "a certificate clears the failure");

        repo.apply_certificate_report(&reported.name, CertificateReport::Failed).await.unwrap();
        assert_eq!(read(reported.id).await, (Some(expires_at), true), "a failure keeps the certificate");

        repo.update(&reported).await.unwrap();
        repo.update_verification_status(reported.id, "Verified", "a_record_valid", None).await.unwrap();
        assert_eq!(read(reported.id).await, (Some(expires_at), true), "other changes keep both");

        repo.apply_certificate_report("unknown.test", issued).await.unwrap();
        assert_eq!(read(other.id).await, (None, false));
        repo.delete(reported.id).await.unwrap();
        repo.delete(other.id).await.unwrap();
    }

    #[tokio::test]
    #[ignore = "needs PostgreSQL"]
    async fn create_limited_counts_only_own_domains() {
        let repo = PgDomainRepository::new(test_pool().await);
        let owner = Uuid::new_v4().to_string();

        repo.create(&domain(&owner, true)).await.unwrap();
        repo.create_limited(&domain(&owner, false), Some(1)).await.unwrap();
        let err = repo.create_limited(&domain(&owner, false), Some(1)).await.unwrap_err();
        assert_eq!(err.code, ErrorCode::UpgradeRequired);
        assert_eq!(err.entitlement.unwrap().usage, Some(1), "the shared domain is not counted");
        repo.create_limited(&domain(&owner, false), None).await.unwrap();
    }

    #[tokio::test]
    #[ignore = "needs PostgreSQL"]
    async fn concurrent_creates_cannot_both_pass() {
        let repo = std::sync::Arc::new(PgDomainRepository::new(test_pool().await));
        let owner = Uuid::new_v4().to_string();
        let attempts = (0..5).map(|_| {
            let (repo, d) = (repo.clone(), domain(&owner, false));
            tokio::spawn(async move { repo.create_limited(&d, Some(2)).await.is_ok() })
        });
        let created = futures::future::join_all(attempts).await.into_iter().filter(|r| *r.as_ref().unwrap()).count();
        assert_eq!(created, 2);
    }
}
