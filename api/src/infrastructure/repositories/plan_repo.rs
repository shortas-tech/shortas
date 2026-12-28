//! Plan repository implementation using SQLx.

use std::collections::{BTreeMap, HashSet};
use std::time::{Duration, Instant};

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sqlx::{postgres::PgRow, AssertSqlSafe, PgConnection, PgPool, Postgres, Row, SqlSafeStr, Transaction};
use tracing::warn;
use uuid::Uuid;

use super::conversion_repo::queue_propagation;
use super::{audit_log, plan_limits, route_coverage};
use crate::domain::entities::{
    actions, Actor, ApiError, AuditEntry, AuditTarget, BillingInterval, EntitlementGrant, EntitlementKey, EntitlementValue, Entitlements,
    ErrorCode, OutboxMessage, Plan, PlanPrice, ResourceUsage, Result,
};
use crate::domain::traits::{FeatureCounts, PlanImpact, PlanInput, PlanRepository, ResourceCounts, SuspendableKind, SuspensionChanges, UserPlan};

/// What each owner keeps within a limit, by `plan_order`: `was` is the stored
/// suspension and `suspend` the one the limit asks for (NULL for unlimited).
/// These read the owners and their limits from a relation `limits` that the
/// caller defines, so that applying a limit to one owner and previewing one
/// for many are the same calculation.
const RANKED_DOMAINS: &str = "\
    SELECT l.owner_id, d.id, d.suspended_by_plan AS was, \
           l.domains IS NOT NULL \
               AND ROW_NUMBER() OVER (PARTITION BY l.owner_id ORDER BY d.plan_order, d.id) > l.domains AS suspend \
    FROM limits l JOIN route_domains d ON d.owner_id = l.owner_id \
    WHERE NOT d.is_shared";

const RANKED_WORKSPACES: &str = "\
    SELECT l.owner_id, w.id, w.suspended_by_plan AS was, \
           l.workspaces IS NOT NULL \
               AND ROW_NUMBER() OVER (PARTITION BY l.owner_id ORDER BY w.plan_order, w.id) > l.workspaces AS suspend \
    FROM limits l \
    JOIN user_workspaces uw ON uw.user_id = l.owner_id AND uw.role = 'Owner' \
    JOIN workspaces w ON w.id = uw.workspace_id \
    WHERE w.type <> 'System'";

/// Per workspace the owner owns, personal one included.
const RANKED_MEMBERS: &str = "\
    SELECT l.owner_id, m.id, m.suspended_by_plan AS was, \
           l.members IS NOT NULL \
               AND ROW_NUMBER() OVER (PARTITION BY l.owner_id, m.workspace_id ORDER BY m.plan_order, m.id) > l.members \
               AS suspend \
    FROM limits l \
    JOIN user_workspaces o ON o.user_id = l.owner_id AND o.role = 'Owner' \
    JOIN user_workspaces m ON m.workspace_id = o.workspace_id \
    WHERE m.role <> 'Owner'";

/// Variants are not ranked: they follow their main route when served.
fn ranked_routes() -> String {
    format!(
        "SELECT owner_id, id, suspended_by_plan AS was, \
                routes IS NOT NULL \
                    AND ROW_NUMBER() OVER (PARTITION BY owner_id ORDER BY plan_order, id) > routes AS suspend \
         FROM ({owned}) owned",
        owned = plan_limits::owned_routes("limits", "o.owner_id, o.routes")
    )
}

/// Conversions have no limit: they are all on or all off.
const RANKED_CONVERSIONS: &str = "\
    SELECT l.owner_id, c.id, c.suspended_by_plan AS was, NOT l.conversions AS suspend \
    FROM limits l \
    JOIN user_workspaces o ON o.user_id = l.owner_id AND o.role = 'Owner' \
    JOIN conversions c ON c.workspace_id = o.workspace_id";

/// Applies the limit $2 (column `limit` of the ranking) to the owner $1. Only
/// rows whose flag changes are written.
fn reconcile_sql(table: &str, limit: &str, ranked: &str) -> String {
    format!(
        "WITH limits AS (SELECT $1::text AS owner_id, $2::bigint AS {limit}), ranked AS ({ranked}) \
         UPDATE {table} t SET suspended_by_plan = r.suspend \
         FROM ranked r \
         WHERE t.id = r.id AND t.suspended_by_plan <> r.suspend \
         RETURNING t.id"
    )
}

/// The limits of many owners at once, bound by `PreviewLimits::bind`.
const PREVIEW_LIMITS: &str = "\
    limits AS (SELECT * FROM UNNEST($1::text[], $2::bigint[], $3::bigint[], $4::bigint[], $5::bigint[], $6::boolean[]) \
        AS l (owner_id, domains, workspaces, members, routes, conversions))";

/// Per owner, how many resources of one kind the limits suspend and restore.
fn preview_sql(ranked: &str) -> String {
    format!(
        "WITH {PREVIEW_LIMITS}, ranked AS ({ranked}) \
         SELECT owner_id, COUNT(*) FILTER (WHERE suspend), COUNT(*) FILTER (WHERE was) \
         FROM ranked WHERE was <> suspend GROUP BY owner_id"
    )
}

/// `preview_sql` for routes, plus one row without an owner: how many routes
/// stop and start redirecting. One query, because ranking the routes is most
/// of the work.
///
/// A route stops when it is suspended itself or its domain is, which may be
/// another user's. Routes an administrator (on the route or its Owner) or a
/// safety check stops anyway are left out; keep that in step with `served()`
/// in the route service.
fn preview_routes_sql() -> String {
    format!(
        "WITH {PREVIEW_LIMITS}, \
         domains AS MATERIALIZED (SELECT id, was, suspend FROM ({RANKED_DOMAINS}) d WHERE was <> suspend), \
         own AS MATERIALIZED (SELECT owner_id, id, was, suspend FROM ({routes}) o WHERE was <> suspend), \
         owners AS ( \
             SELECT DISTINCT ON (workspace_id) workspace_id AS workspace, user_id \
             FROM user_workspaces WHERE role = 'Owner' ORDER BY workspace_id), \
         touched AS (SELECT id FROM own UNION SELECT r.id FROM routes r JOIN domains d ON d.id = r.domain_id), \
         serving AS ( \
             SELECT r.id, \
                    r.suspended_by_plan OR COALESCE(rd.suspended_by_plan, FALSE) AS was, \
                    COALESCE(o.suspend, r.suspended_by_plan) \
                        OR COALESCE(d.suspend, rd.suspended_by_plan, FALSE) AS stopped \
             FROM touched t \
             JOIN routes r ON r.id = t.id \
             JOIN route_properties p ON p.route_id = r.id \
             LEFT JOIN own o ON o.id = r.id \
             LEFT JOIN domains d ON d.id = r.domain_id \
             LEFT JOIN route_domains rd ON rd.id = r.domain_id \
             LEFT JOIN owners w ON w.workspace = p.workspace_id \
             LEFT JOIN users u ON u.id = COALESCE(w.user_id, p.owner_id) \
             WHERE r.switch = 'main' AND r.status = 'Active' AND r.admin_blocked_at IS NULL \
               AND u.blocked_at IS NULL) \
         SELECT owner_id, COUNT(*) FILTER (WHERE suspend), COUNT(*) FILTER (WHERE was) FROM own GROUP BY owner_id \
         UNION ALL \
         SELECT NULL, COUNT(*) FILTER (WHERE stopped), COUNT(*) FILTER (WHERE was) FROM serving WHERE was <> stopped",
        routes = ranked_routes()
    )
}

/// How long a preview may take in total.
const PREVIEW_TIME: Duration = Duration::from_secs(10);

/// A limit as the queries take it.
fn sql_limit(entitlements: &Entitlements, key: EntitlementKey) -> Option<i64> {
    entitlements.limit(key).map(|l| l.min(i64::MAX as u64) as i64)
}

/// The new limits of everyone on a plan, one array per `PREVIEW_LIMITS` column.
#[derive(Default)]
struct PreviewLimits {
    owners: Vec<String>,
    domains: Vec<Option<i64>>,
    workspaces: Vec<Option<i64>>,
    members: Vec<Option<i64>>,
    routes: Vec<Option<i64>>,
    conversions: Vec<bool>,
}

impl PreviewLimits {
    fn push(&mut self, owner: String, e: &Entitlements) {
        self.owners.push(owner);
        self.domains.push(sql_limit(e, EntitlementKey::CustomDomains));
        self.workspaces.push(sql_limit(e, EntitlementKey::Workspaces));
        self.members.push(sql_limit(e, EntitlementKey::WorkspaceMembers));
        self.routes.push(sql_limit(e, EntitlementKey::Routes));
        self.conversions.push(e.enabled(EntitlementKey::Conversions));
    }

    /// Runs one preview query in what is left of the time.
    async fn fetch<T>(&self, tx: &mut Transaction<'_, Postgres>, sql: impl SqlSafeStr, until: Instant) -> Result<Vec<T>>
    where
        T: for<'r> sqlx::FromRow<'r, PgRow> + Send + Unpin,
    {
        limit_time(tx, until).await?;
        sqlx::query_as(sql)
            .bind(&self.owners)
            .bind(&self.domains)
            .bind(&self.workspaces)
            .bind(&self.members)
            .bind(&self.routes)
            .bind(&self.conversions)
            .fetch_all(&mut **tx)
            .await
            .map_err(preview_err)
    }
}

fn preview_timed_out() -> ApiError {
    ApiError::new(ErrorCode::ServiceUnavailable, "Working out the impact took too long; try again later")
}

/// Statements stopped by their time limit are reported as such.
fn preview_err(e: sqlx::Error) -> ApiError {
    if is_violation(&e, QUERY_CANCELED) {
        preview_timed_out()
    } else {
        db_err(e)
    }
}

/// Stops the transaction's next statement at `until`.
async fn limit_time(tx: &mut Transaction<'_, Postgres>, until: Instant) -> Result<()> {
    let left = until.saturating_duration_since(Instant::now()).as_millis();
    if left == 0 {
        return Err(preview_timed_out());
    }
    sqlx::query("SELECT set_config('statement_timeout', $1, TRUE)")
        .bind(left.to_string())
        .execute(&mut **tx)
        .await
        .map_err(db_err)?;
    Ok(())
}

fn db_err(e: sqlx::Error) -> ApiError {
    ApiError::internal(e.to_string())
}

fn is_violation(e: &sqlx::Error, code: &str) -> bool {
    matches!(e, sqlx::Error::Database(d) if d.code().as_deref() == Some(code))
}

const UNIQUE_VIOLATION: &str = "23505";
const FOREIGN_KEY_VIOLATION: &str = "23503";
const QUERY_CANCELED: &str = "57014";

/// A plan as an admin submitted it, for the audit log.
fn input_json(input: &PlanInput) -> serde_json::Value {
    let entitlements: serde_json::Map<String, serde_json::Value> =
        input.entitlements.iter().map(|(k, v)| (k.as_str().to_string(), v.to_json())).collect();
    serde_json::json!({
        "key": input.key,
        "name": input.name,
        "price": input.price.as_ref().map(|p| serde_json::json!({
            "amount_cents": p.amount_cents,
            "currency": p.currency,
            "interval": p.interval.as_str(),
        })),
        "is_default": input.is_default,
        "entitlements": entitlements,
    })
}

fn plan_json(plan: &Option<Plan>) -> Option<serde_json::Value> {
    plan.as_ref().and_then(|p| serde_json::to_value(p).ok())
}

type Values = BTreeMap<EntitlementKey, EntitlementValue>;

/// Whether two plans' values allow the same; a missing key is off or zero.
fn same_values(a: &Values, b: &Values) -> bool {
    let all = |values| Entitlements::resolve("", values, &Values::new());
    all(a) == all(b)
}

/// Queue an outbox message in the caller's transaction.
pub(crate) async fn queue_message(tx: &mut Transaction<'_, Postgres>, message: &OutboxMessage) -> Result<()> {
    sqlx::query("INSERT INTO outbox_messages (id, message_type, payload, max_retries) VALUES ($1, $2, $3, $4)")
        .bind(message.id)
        .bind(message.message_type.as_str())
        .bind(message.payload.to_string())
        .bind(message.max_retries)
        .execute(&mut **tx)
        .await
        .map_err(db_err)?;
    Ok(())
}

/// Queue a reconcile for every user on `plan_id`.
async fn queue_reconcile_for_plan(tx: &mut Transaction<'_, Postgres>, plan_id: Uuid) -> Result<()> {
    let users: Vec<String> = sqlx::query_scalar("SELECT id FROM users WHERE plan_id = $1")
        .bind(plan_id)
        .fetch_all(&mut **tx)
        .await
        .map_err(db_err)?;
    for user in users {
        queue_message(tx, &OutboxMessage::reconcile_entitlements(&user)).await?;
    }
    Ok(())
}

/// Parse stored values, skipping keys the code no longer knows.
pub(super) fn parse_value(key: &str, value: &serde_json::Value) -> Option<(EntitlementKey, EntitlementValue)> {
    let parsed = key
        .parse::<EntitlementKey>()
        .and_then(|k| EntitlementValue::from_json(k, value).map(|v| (k, v)));
    match parsed {
        Ok(pair) => Some(pair),
        Err(e) => {
            warn!(key, error = %e.message, "Ignoring stored entitlement value");
            None
        }
    }
}

enum UsageBind {
    Text(String),
    Id(Uuid),
}

impl From<&str> for UsageBind {
    fn from(s: &str) -> Self {
        UsageBind::Text(s.to_string())
    }
}

impl From<Uuid> for UsageBind {
    fn from(id: Uuid) -> Self {
        UsageBind::Id(id)
    }
}

/// PostgreSQL plan repository.
pub struct PgPlanRepository {
    pool: PgPool,
}

impl PgPlanRepository {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    fn map_plan(row: &PgRow, values: BTreeMap<EntitlementKey, EntitlementValue>) -> Result<Plan> {
        let price_cents: Option<i64> = row.try_get("price_cents").map_err(db_err)?;
        let currency: Option<String> = row.try_get("currency").map_err(db_err)?;
        let interval: Option<String> = row.try_get("billing_interval").map_err(db_err)?;
        let price = match (price_cents, currency, interval) {
            (Some(amount_cents), Some(currency), Some(interval)) => Some(PlanPrice {
                amount_cents,
                currency: currency.trim().to_string(),
                interval: BillingInterval::parse(&interval)?,
            }),
            _ => None,
        };
        Ok(Plan {
            id: row.try_get("id").map_err(db_err)?,
            key: row.try_get("key").map_err(db_err)?,
            name: row.try_get("name").map_err(db_err)?,
            price,
            is_default: row.try_get("is_default").map_err(db_err)?,
            entitlements: values,
            created_at: row.try_get("created_at").map_err(db_err)?,
            updated_at: row.try_get("updated_at").map_err(db_err)?,
        })
    }

    async fn values_of(
        conn: &mut PgConnection,
        plan_ids: &[Uuid],
    ) -> Result<BTreeMap<Uuid, BTreeMap<EntitlementKey, EntitlementValue>>> {
        let rows = sqlx::query("SELECT plan_id, key, value FROM plan_entitlements WHERE plan_id = ANY($1)")
            .bind(plan_ids)
            .fetch_all(conn)
            .await
            .map_err(db_err)?;
        let mut out: BTreeMap<Uuid, BTreeMap<_, _>> = BTreeMap::new();
        for row in rows {
            let plan_id: Uuid = row.try_get("plan_id").map_err(db_err)?;
            let key: String = row.try_get("key").map_err(db_err)?;
            let value: serde_json::Value = row.try_get("value").map_err(db_err)?;
            if let Some((k, v)) = parse_value(&key, &value) {
                out.entry(plan_id).or_default().insert(k, v);
            }
        }
        Ok(out)
    }

    async fn plans_where(&self, filter: &'static str, id: Option<Uuid>) -> Result<Vec<Plan>> {
        let mut conn = self.pool.acquire().await.map_err(db_err)?;
        Self::read_plans(&mut conn, filter, id).await
    }

    /// The plan as `conn` sees it: inside a transaction, with its own changes.
    async fn read_plan(conn: &mut PgConnection, id: Uuid) -> Result<Option<Plan>> {
        Ok(Self::read_plans(conn, "WHERE id = $1", Some(id)).await?.pop())
    }

    async fn read_plans(conn: &mut PgConnection, filter: &'static str, id: Option<Uuid>) -> Result<Vec<Plan>> {
        let sql = format!("SELECT * FROM plans {filter} ORDER BY price_cents NULLS FIRST, created_at");
        let rows = sqlx::query(AssertSqlSafe(sql)).bind(id).fetch_all(&mut *conn).await.map_err(db_err)?;
        let ids: Vec<Uuid> = rows.iter().map(|r| r.try_get("id")).collect::<std::result::Result<_, _>>().map_err(db_err)?;
        let mut values = Self::values_of(conn, &ids).await?;
        rows.iter()
            .map(|r| {
                let id: Uuid = r.try_get("id").map_err(db_err)?;
                Self::map_plan(r, values.remove(&id).unwrap_or_default())
            })
            .collect()
    }

    async fn write_values(
        tx: &mut Transaction<'_, Postgres>,
        plan_id: Uuid,
        values: &BTreeMap<EntitlementKey, EntitlementValue>,
    ) -> Result<()> {
        sqlx::query("DELETE FROM plan_entitlements WHERE plan_id = $1")
            .bind(plan_id)
            .execute(&mut **tx)
            .await
            .map_err(db_err)?;
        for (key, value) in values {
            sqlx::query("INSERT INTO plan_entitlements (plan_id, key, value) VALUES ($1, $2, $3)")
                .bind(plan_id)
                .bind(key.as_str())
                .bind(value.to_json())
                .execute(&mut **tx)
                .await
                .map_err(db_err)?;
        }
        Ok(())
    }

    /// Creates the plan, or replaces it if `update` holds what the edit is
    /// based on (`None` in it: whatever is stored).
    async fn write_plan(
        &self,
        id: Uuid,
        input: &PlanInput,
        update: Option<Option<DateTime<Utc>>>,
        actor: &Actor,
    ) -> Result<Plan> {
        let mut tx = self.pool.begin().await.map_err(db_err)?;
        // One plan write at a time: a new default also changes the old one.
        plan_limits::lock(&mut tx, "plans").await?;

        let before = match update {
            None => None,
            Some(based_on) => {
                let stored =
                    Self::read_plan(&mut tx, id).await?.ok_or_else(|| ApiError::not_found("Plan", &id.to_string()))?;
                if based_on.is_some_and(|at| at != stored.updated_at) {
                    return Err(ApiError::conflict("The plan was changed since you opened it; nothing was saved"));
                }
                if input.key != stored.key {
                    return Err(ApiError::validation(format!("The key of plan '{}' cannot be changed", stored.key)));
                }
                if stored.is_default && !input.is_default {
                    return Err(ApiError::validation(
                        "The default plan stays the default until another plan is made the default",
                    ));
                }
                Some(stored)
            }
        };
        if input.is_default {
            sqlx::query("UPDATE plans SET is_default = FALSE, updated_at = NOW() WHERE is_default AND id <> $1")
                .bind(id)
                .execute(&mut *tx)
                .await
                .map_err(db_err)?;
        }

        let (price_cents, currency, interval) = match &input.price {
            Some(p) => (Some(p.amount_cents), Some(p.currency.clone()), Some(p.interval.as_str())),
            None => (None, None, None),
        };
        let sql = if before.is_none() {
            "INSERT INTO plans (id, key, name, price_cents, currency, billing_interval, is_default) \
             VALUES ($1, $2, $3, $4, $5, $6, $7)"
        } else {
            "UPDATE plans SET key = $2, name = $3, price_cents = $4, currency = $5, \
             billing_interval = $6, is_default = $7, updated_at = NOW() WHERE id = $1"
        };
        sqlx::query(sql)
            .bind(id)
            .bind(&input.key)
            .bind(&input.name)
            .bind(price_cents)
            .bind(currency)
            .bind(interval)
            .bind(input.is_default)
            .execute(&mut *tx)
            .await
            .map_err(|e| {
                if is_violation(&e, UNIQUE_VIOLATION) {
                    ApiError::conflict(format!("A plan with key '{}' already exists", input.key))
                } else {
                    db_err(e)
                }
            })?;

        Self::write_values(&mut tx, id, &input.entitlements).await?;
        if before.as_ref().is_some_and(|b| !same_values(&b.entitlements, &input.entitlements)) {
            queue_reconcile_for_plan(&mut tx, id).await?;
        }
        let action = if before.is_none() { actions::PLAN_CREATE } else { actions::PLAN_UPDATE };
        let entry =
            AuditEntry::new(actor, action, AuditTarget::Plan, id.to_string(), plan_json(&before), Some(input_json(input)));
        audit_log::record(&mut tx, &entry).await?;
        let saved = Self::read_plan(&mut tx, id).await?.ok_or_else(|| ApiError::internal("Plan vanished after save"))?;
        tx.commit().await.map_err(db_err)?;
        Ok(saved)
    }

    async fn usage(&self, sql: impl SqlSafeStr, bind: impl Into<UsageBind>) -> Result<ResourceUsage> {
        let query = sqlx::query_as::<Postgres, (i64, i64)>(sql);
        let query = match bind.into() {
            UsageBind::Text(s) => query.bind(s),
            UsageBind::Id(id) => query.bind(id),
        };
        let (used, suspended) = query.fetch_one(&self.pool).await.map_err(db_err)?;
        Ok(ResourceUsage { used: used.max(0) as u64, suspended: suspended.max(0) as u64 })
    }

    fn map_grant(row: &PgRow) -> Result<Option<EntitlementGrant>> {
        let key: String = row.try_get("key").map_err(db_err)?;
        let value: serde_json::Value = row.try_get("value").map_err(db_err)?;
        let Some((key, value)) = parse_value(&key, &value) else {
            return Ok(None);
        };
        let created_at: DateTime<Utc> = row.try_get("created_at").map_err(db_err)?;
        Ok(Some(EntitlementGrant {
            user_id: row.try_get("user_id").map_err(db_err)?,
            key,
            value,
            created_by: row.try_get("created_by").map_err(db_err)?,
            created_at,
        }))
    }
}

#[async_trait]
impl PlanRepository for PgPlanRepository {
    async fn list(&self) -> Result<Vec<Plan>> {
        self.plans_where("WHERE $1::uuid IS NULL", None).await
    }

    async fn get(&self, id: Uuid) -> Result<Option<Plan>> {
        Ok(self.plans_where("WHERE id = $1", Some(id)).await?.pop())
    }

    async fn create(&self, input: &PlanInput, actor: &Actor) -> Result<Plan> {
        self.write_plan(Uuid::new_v4(), input, None, actor).await
    }

    async fn update(&self, id: Uuid, input: &PlanInput, based_on: Option<DateTime<Utc>>, actor: &Actor) -> Result<Plan> {
        self.write_plan(id, input, Some(based_on), actor).await
    }

    async fn user_counts(&self) -> Result<BTreeMap<Uuid, u64>> {
        let rows: Vec<(Uuid, i64)> = sqlx::query_as("SELECT plan_id, COUNT(*) FROM users GROUP BY plan_id")
            .fetch_all(&self.pool)
            .await
            .map_err(db_err)?;
        Ok(rows.into_iter().map(|(id, n)| (id, n.max(0) as u64)).collect())
    }

    async fn preview(&self, id: Uuid, values: &BTreeMap<EntitlementKey, EntitlementValue>) -> Result<PlanImpact> {
        let until = Instant::now() + PREVIEW_TIME;
        let mut tx = self.pool.begin().await.map_err(db_err)?;
        // Every query sees the same moment, and nothing can be written.
        sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ, READ ONLY")
            .execute(&mut *tx)
            .await
            .map_err(db_err)?;
        limit_time(&mut tx, until).await?;
        let plan = Self::read_plan(&mut tx, id).await?.ok_or_else(|| ApiError::not_found("Plan", &id.to_string()))?;
        let users: Vec<String> = sqlx::query_scalar("SELECT id FROM users WHERE plan_id = $1")
            .bind(id)
            .fetch_all(&mut *tx)
            .await
            .map_err(preview_err)?;
        let mut impact = PlanImpact { users: users.len() as u64, ..Default::default() };
        if users.is_empty() || same_values(&plan.entitlements, values) {
            return Ok(impact);
        }

        limit_time(&mut tx, until).await?;
        let granted: Vec<(String, String, serde_json::Value)> = sqlx::query_as(
            "SELECT g.user_id, g.key, g.value FROM user_entitlement_grants g \
             JOIN users u ON u.id = g.user_id WHERE u.plan_id = $1",
        )
        .bind(id)
        .fetch_all(&mut *tx)
        .await
        .map_err(preview_err)?;
        let mut grants: BTreeMap<String, Values> = BTreeMap::new();
        for (user, key, value) in granted {
            if let Some((key, value)) = parse_value(&key, &value) {
                grants.entry(user).or_default().insert(key, value);
            }
        }

        let mut affected: HashSet<String> = HashSet::new();
        let mut limits = PreviewLimits::default();
        for user in users {
            let own = grants.remove(&user).unwrap_or_default();
            let before = Entitlements::resolve(&plan.key, &plan.entitlements, &own);
            let after = Entitlements::resolve(&plan.key, values, &own);
            let FeatureCounts { conversions: conversions_off, mcp: mcp_off, api: api_off } = &mut impact.losing;
            let FeatureCounts { conversions: conversions_on, mcp: mcp_on, api: api_on } = &mut impact.gaining;
            for (key, off, on) in [
                (EntitlementKey::Conversions, conversions_off, conversions_on),
                (EntitlementKey::Mcp, mcp_off, mcp_on),
                (EntitlementKey::Api, api_off, api_on),
            ] {
                match (before.enabled(key), after.enabled(key)) {
                    (true, false) => *off += 1,
                    (false, true) => *on += 1,
                    _ => continue,
                }
                affected.insert(user.clone());
            }
            limits.push(user, &after);
        }

        let ResourceCounts { routes, domains, workspaces, members, conversions } = &mut impact.suspends;
        let back = &mut impact.restores;
        for (sql, suspends, restores) in [
            (preview_routes_sql(), routes, &mut back.routes),
            (preview_sql(RANKED_DOMAINS), domains, &mut back.domains),
            (preview_sql(RANKED_WORKSPACES), workspaces, &mut back.workspaces),
            (preview_sql(RANKED_MEMBERS), members, &mut back.members),
            (preview_sql(RANKED_CONVERSIONS), conversions, &mut back.conversions),
        ] {
            let changed: Vec<(Option<String>, i64, i64)> = limits.fetch(&mut tx, AssertSqlSafe(sql), until).await?;
            for (owner, off, on) in changed {
                let (off, on) = (off.max(0) as u64, on.max(0) as u64);
                if let Some(owner) = owner {
                    *suspends += off;
                    *restores += on;
                    affected.insert(owner);
                } else {
                    (impact.routes_stopping, impact.routes_starting) = (off, on);
                }
            }
        }
        impact.affected_users = affected.len() as u64;
        Ok(impact)
    }

    async fn delete(&self, id: Uuid, actor: &Actor) -> Result<()> {
        let mut tx = self.pool.begin().await.map_err(db_err)?;
        plan_limits::lock(&mut tx, "plans").await?;
        let before = Self::read_plan(&mut tx, id).await?;
        match &before {
            None => return Err(ApiError::not_found("Plan", &id.to_string())),
            Some(plan) if plan.is_default => return Err(ApiError::conflict("The default plan cannot be deleted")),
            Some(_) => {}
        }
        sqlx::query("DELETE FROM plans WHERE id = $1")
            .bind(id)
            .execute(&mut *tx)
            .await
            .map_err(|e| {
                if is_violation(&e, FOREIGN_KEY_VIOLATION) {
                    ApiError::conflict("Users are on this plan; move them to another plan first")
                } else {
                    db_err(e)
                }
            })?;
        let entry = AuditEntry::new(actor, actions::PLAN_DELETE, AuditTarget::Plan, id.to_string(), plan_json(&before), None);
        audit_log::record(&mut tx, &entry).await?;
        tx.commit().await.map_err(db_err)
    }

    async fn user_plan(&self, user_id: &str) -> Result<Option<UserPlan>> {
        let plan_id: Option<Uuid> = sqlx::query_scalar("SELECT plan_id FROM users WHERE id = $1")
            .bind(user_id)
            .fetch_optional(&self.pool)
            .await
            .map_err(db_err)?;
        let Some(plan_id) = plan_id else {
            return Ok(None);
        };
        let plan = self.get(plan_id).await?.ok_or_else(|| ApiError::internal("User's plan is missing"))?;
        let rows = sqlx::query("SELECT * FROM user_entitlement_grants WHERE user_id = $1 ORDER BY key")
            .bind(user_id)
            .fetch_all(&self.pool)
            .await
            .map_err(db_err)?;
        let grants = rows.iter().map(Self::map_grant).filter_map(Result::transpose).collect::<Result<_>>()?;
        Ok(Some(UserPlan { plan, grants }))
    }

    async fn set_user_plan(&self, user_id: &str, plan_id: Uuid, actor: &Actor) -> Result<()> {
        let mut tx = self.pool.begin().await.map_err(db_err)?;
        let before: Option<Uuid> = sqlx::query_scalar("SELECT plan_id FROM users WHERE id = $1 FOR UPDATE")
            .bind(user_id)
            .fetch_optional(&mut *tx)
            .await
            .map_err(db_err)?
            .ok_or_else(|| ApiError::not_found("User", user_id))?;
        sqlx::query("UPDATE users SET plan_id = $2, updated_at = NOW() WHERE id = $1")
            .bind(user_id)
            .bind(plan_id)
            .execute(&mut *tx)
            .await
            .map_err(|e| {
                if is_violation(&e, FOREIGN_KEY_VIOLATION) {
                    ApiError::not_found("Plan", &plan_id.to_string())
                } else {
                    db_err(e)
                }
            })?;
        queue_message(&mut tx, &OutboxMessage::reconcile_entitlements(user_id)).await?;
        let entry = AuditEntry::new(
            actor,
            actions::USER_PLAN_SET,
            AuditTarget::User,
            user_id,
            Some(serde_json::json!({ "plan_id": before })),
            Some(serde_json::json!({ "plan_id": plan_id })),
        );
        audit_log::record(&mut tx, &entry).await?;
        tx.commit().await.map_err(db_err)
    }

    async fn set_grant(
        &self,
        user_id: &str,
        key: EntitlementKey,
        value: EntitlementValue,
        actor: &Actor,
    ) -> Result<EntitlementGrant> {
        let created_by = actor.id.as_str();
        let mut tx = self.pool.begin().await.map_err(db_err)?;
        let before: Option<serde_json::Value> =
            sqlx::query_scalar("SELECT value FROM user_entitlement_grants WHERE user_id = $1 AND key = $2 FOR UPDATE")
                .bind(user_id)
                .bind(key.as_str())
                .fetch_optional(&mut *tx)
                .await
                .map_err(db_err)?;
        let row = sqlx::query(
            "INSERT INTO user_entitlement_grants (user_id, key, value, created_by) VALUES ($1, $2, $3, $4) \
             ON CONFLICT (user_id, key) DO UPDATE \
                SET value = EXCLUDED.value, created_by = EXCLUDED.created_by, created_at = NOW() \
             RETURNING *",
        )
        .bind(user_id)
        .bind(key.as_str())
        .bind(value.to_json())
        .bind(created_by)
        .fetch_one(&mut *tx)
        .await
        .map_err(|e| {
            if is_violation(&e, FOREIGN_KEY_VIOLATION) {
                ApiError::not_found("User", user_id)
            } else {
                db_err(e)
            }
        })?;
        queue_message(&mut tx, &OutboxMessage::reconcile_entitlements(user_id)).await?;
        let entry = AuditEntry::new(
            actor,
            actions::USER_GRANT_SET,
            AuditTarget::User,
            user_id,
            // Null is an unlimited grant, so no grant leaves the key out.
            Some(match before {
                Some(before) => serde_json::json!({ key.as_str(): before }),
                None => serde_json::json!({}),
            }),
            Some(serde_json::json!({ key.as_str(): value.to_json() })),
        );
        audit_log::record(&mut tx, &entry).await?;
        tx.commit().await.map_err(db_err)?;
        Self::map_grant(&row)?.ok_or_else(|| ApiError::internal("Saved grant could not be read"))
    }

    async fn delete_grant(&self, user_id: &str, key: EntitlementKey, actor: &Actor) -> Result<bool> {
        let mut tx = self.pool.begin().await.map_err(db_err)?;
        let before: Option<serde_json::Value> =
            sqlx::query_scalar("DELETE FROM user_entitlement_grants WHERE user_id = $1 AND key = $2 RETURNING value")
                .bind(user_id)
                .bind(key.as_str())
                .fetch_optional(&mut *tx)
                .await
                .map_err(db_err)?;
        let deleted = before.is_some();
        if deleted {
            queue_message(&mut tx, &OutboxMessage::reconcile_entitlements(user_id)).await?;
            let entry = AuditEntry::new(
                actor,
                actions::USER_GRANT_DELETE,
                AuditTarget::User,
                user_id,
                Some(serde_json::json!({ key.as_str(): before })),
                None,
            );
            audit_log::record(&mut tx, &entry).await?;
        }
        tx.commit().await.map_err(db_err)?;
        Ok(deleted)
    }

    async fn default_plan(&self) -> Result<Plan> {
        self.plans_where("WHERE is_default AND $1::uuid IS NULL", None)
            .await?
            .pop()
            .ok_or_else(|| ApiError::internal("No default plan is configured"))
    }

    async fn domain_usage(&self, owner_id: &str) -> Result<ResourceUsage> {
        self.usage(
            "SELECT COUNT(*), COUNT(*) FILTER (WHERE suspended_by_plan) \
             FROM route_domains WHERE owner_id = $1 AND NOT is_shared",
            owner_id,
        )
        .await
    }

    async fn workspace_usage(&self, owner_id: &str) -> Result<ResourceUsage> {
        self.usage(
            "SELECT COUNT(*), COUNT(*) FILTER (WHERE w.suspended_by_plan) \
             FROM workspaces w JOIN user_workspaces uw ON uw.workspace_id = w.id \
             WHERE uw.user_id = $1 AND uw.role = 'Owner' AND w.type <> 'System'",
            owner_id,
        )
        .await
    }

    async fn route_usage(&self, owner_id: &str) -> Result<ResourceUsage> {
        self.usage(AssertSqlSafe(plan_limits::route_usage_sql()), owner_id).await
    }

    async fn apply_suspensions(&self, owner_id: &str, entitlements: &Entitlements) -> Result<SuspensionChanges> {
        let limit = |key: EntitlementKey| sql_limit(entitlements, key);
        let mut tx = self.pool.begin().await.map_err(db_err)?;
        plan_limits::lock(&mut tx, &plan_limits::owner_lock(owner_id)).await?;

        let mut changes = SuspensionChanges::default();
        for (sql, key, out) in [
            (reconcile_sql("route_domains", "domains", RANKED_DOMAINS), EntitlementKey::CustomDomains, &mut changes.domains),
            (reconcile_sql("workspaces", "workspaces", RANKED_WORKSPACES), EntitlementKey::Workspaces, &mut changes.workspaces),
            (
                reconcile_sql("user_workspaces", "members", RANKED_MEMBERS),
                EntitlementKey::WorkspaceMembers,
                &mut changes.memberships,
            ),
        ] {
            *out = sqlx::query_scalar(AssertSqlSafe(sql))
                .bind(owner_id)
                .bind(limit(key))
                .fetch_all(&mut *tx)
                .await
                .map_err(db_err)?;
        }
        for domain in &changes.domains {
            queue_message(&mut tx, &OutboxMessage::sync_domain_routes(*domain)).await?;
        }
        changes.routes = sqlx::query_scalar(AssertSqlSafe(reconcile_sql("routes", "routes", &ranked_routes())))
            .bind(owner_id)
            .bind(limit(EntitlementKey::Routes))
            .fetch_all(&mut *tx)
            .await
            .map_err(db_err)?;
        for route in &changes.routes {
            queue_message(&mut tx, &OutboxMessage::sync_route(*route)).await?;
        }

        let suspend = !entitlements.enabled(EntitlementKey::Conversions);
        let owned: Vec<Uuid> = sqlx::query_scalar(
            "SELECT workspace_id FROM user_workspaces WHERE user_id = $1 AND role = 'Owner' ORDER BY workspace_id",
        )
        .bind(owner_id)
        .fetch_all(&mut *tx)
        .await
        .map_err(db_err)?;
        for workspace in owned {
            route_coverage::lock_for_conversions(&mut tx, workspace).await?;
            let changed: Vec<(Uuid, String)> = sqlx::query_as(
                "UPDATE conversions SET suspended_by_plan = $2 \
                 WHERE workspace_id = $1 AND suspended_by_plan <> $2 RETURNING id, public_key",
            )
            .bind(workspace)
            .bind(suspend)
            .fetch_all(&mut *tx)
            .await
            .map_err(db_err)?;
            if changed.is_empty() {
                continue;
            }
            route_coverage::refresh_workspace(&mut tx, workspace).await?;
            for (id, public_key) in changed {
                queue_propagation(&mut tx, workspace, id, &public_key).await?;
                changes.conversions.push(id);
            }
        }

        tx.commit().await.map_err(db_err)?;
        Ok(changes)
    }

    async fn swap(&self, owner_id: &str, kind: SuspendableKind, suspended_id: Uuid, active_id: Uuid) -> Result<()> {
        // Each query returns (id, suspended_by_plan, plan_order, group) for
        // rows of the owner's; memberships must share a workspace.
        let route_select = format!(
            "SELECT r.id, r.suspended_by_plan, r.plan_order, NULL::uuid AS grp FROM routes r \
             WHERE r.id = ANY($2) AND r.id IN (SELECT id FROM ({owned}) owned) FOR UPDATE",
            owned = plan_limits::owned_routes_of_one()
        );
        let (table, select) = match kind {
            SuspendableKind::Domain => (
                "route_domains",
                "SELECT id, suspended_by_plan, plan_order, NULL::uuid AS grp FROM route_domains \
                 WHERE id = ANY($2) AND owner_id = $1 AND NOT is_shared FOR UPDATE",
            ),
            SuspendableKind::Route => ("routes", route_select.as_str()),
            SuspendableKind::Workspace => (
                "workspaces",
                "SELECT w.id, w.suspended_by_plan, w.plan_order, NULL::uuid AS grp FROM workspaces w \
                 JOIN user_workspaces uw ON uw.workspace_id = w.id \
                 WHERE w.id = ANY($2) AND uw.user_id = $1 AND uw.role = 'Owner' AND w.type <> 'System' \
                 FOR UPDATE OF w",
            ),
            SuspendableKind::Membership => (
                "user_workspaces",
                "SELECT m.id, m.suspended_by_plan, m.plan_order, m.workspace_id AS grp FROM user_workspaces m \
                 JOIN user_workspaces o ON o.workspace_id = m.workspace_id AND o.user_id = $1 AND o.role = 'Owner' \
                 WHERE m.id = ANY($2) AND m.role <> 'Owner' FOR UPDATE OF m",
            ),
        };
        let mut tx = self.pool.begin().await.map_err(db_err)?;
        plan_limits::lock(&mut tx, &plan_limits::owner_lock(owner_id)).await?;
        let rows: Vec<(Uuid, bool, DateTime<Utc>, Option<Uuid>)> = sqlx::query_as(AssertSqlSafe(select))
            .bind(owner_id)
            .bind(vec![suspended_id, active_id])
            .fetch_all(&mut *tx)
            .await
            .map_err(db_err)?;
        let find = |id: Uuid| rows.iter().find(|r| r.0 == id).copied();
        let (Some(suspended), Some(active)) = (find(suspended_id), find(active_id)) else {
            return Err(ApiError::not_found("Resource", &format!("{suspended_id} or {active_id}")));
        };
        if !suspended.1 || active.1 {
            return Err(ApiError::validation(
                "Swap needs a resource suspended by the plan and an active one in its place",
            ));
        }
        if suspended.3 != active.3 {
            return Err(ApiError::validation("Both members must belong to the same workspace"));
        }
        let sql = format!(
            "UPDATE {table} SET plan_order = CASE id WHEN $1 THEN $3 ELSE $4 END WHERE id IN ($1, $2)"
        );
        sqlx::query(AssertSqlSafe(sql))
            .bind(suspended_id)
            .bind(active_id)
            .bind(active.2)
            .bind(suspended.2)
            .execute(&mut *tx)
            .await
            .map_err(db_err)?;
        queue_message(&mut tx, &OutboxMessage::reconcile_entitlements(owner_id)).await?;
        tx.commit().await.map_err(db_err)
    }

    async fn membership_id(&self, workspace_id: Uuid, user_id: &str) -> Result<Option<Uuid>> {
        sqlx::query_scalar("SELECT id FROM user_workspaces WHERE workspace_id = $1 AND user_id = $2")
            .bind(workspace_id)
            .bind(user_id)
            .fetch_optional(&self.pool)
            .await
            .map_err(db_err)
    }

    async fn member_usage(&self, workspace_id: Uuid) -> Result<ResourceUsage> {
        self.usage(
            "SELECT \
                (SELECT COUNT(*) FROM user_workspaces WHERE workspace_id = $1 AND role <> 'Owner') + \
                (SELECT COUNT(*) FROM workspace_invitations \
                  WHERE workspace_id = $1 AND status = 'Pending' AND expires_at > NOW()), \
                (SELECT COUNT(*) FROM user_workspaces \
                  WHERE workspace_id = $1 AND role <> 'Owner' AND suspended_by_plan)",
            workspace_id,
        )
        .await
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::domain::entities::ErrorCode;
    use crate::infrastructure::repositories::conversion_repo::tests::test_pool;

    /// Tests share one database: moving the default plan excludes creating
    /// users, which would otherwise land on the moved default.
    pub(crate) static DEFAULT_PLAN: tokio::sync::RwLock<()> = tokio::sync::RwLock::const_new(());

    pub(crate) async fn insert_user(pool: &PgPool) -> String {
        let _guard = DEFAULT_PLAN.read().await;
        let id = Uuid::new_v4().to_string();
        sqlx::query("INSERT INTO users (id, email, plan_id) VALUES ($1, $2, (SELECT id FROM plans WHERE is_default))")
            .bind(&id)
            .bind(format!("{id}@example.test"))
            .execute(pool)
            .await
            .unwrap();
        id
    }

    pub(crate) fn admin() -> Actor {
        Actor::new("admin", Some("admin@example.test".into()))
    }

    /// The audit entries about one target, oldest first.
    pub(crate) async fn audit_of(pool: &PgPool, target_id: &str) -> Vec<AuditEntry> {
        let filters = crate::domain::traits::AuditFilters {
            target_id: Some(target_id.into()),
            limit: 100,
            ..Default::default()
        };
        let mut entries = audit_log::list(pool, &filters).await.unwrap().items;
        entries.reverse();
        entries
    }

    #[tokio::test]
    #[ignore = "needs PostgreSQL"]
    async fn admin_writes_are_audited_with_before_and_after() {
        let pool = test_pool().await;
        let repo = PgPlanRepository::new(pool.clone());
        let user = insert_user(&pool).await;

        repo.set_grant(&user, EntitlementKey::Routes, EntitlementValue::Limit(Some(50)), &admin()).await.unwrap();
        repo.set_grant(&user, EntitlementKey::Routes, EntitlementValue::Limit(Some(500)), &admin()).await.unwrap();
        repo.delete_grant(&user, EntitlementKey::Routes, &admin()).await.unwrap();
        let plan = repo.create(&input(&format!("p-{}", Uuid::new_v4()), false), &admin()).await.unwrap();
        repo.set_user_plan(&user, plan.id, &admin()).await.unwrap();

        let entries = audit_of(&pool, &user).await;
        let summary: Vec<_> =
            entries.iter().map(|e| (e.action.as_str(), e.before.clone(), e.after.clone())).collect();
        assert_eq!(summary[0], ("user.grant.set", Some(serde_json::json!({})), Some(serde_json::json!({ "routes": 50 }))));
        assert_eq!(summary[1], ("user.grant.set", Some(serde_json::json!({ "routes": 50 })), Some(serde_json::json!({ "routes": 500 }))));
        assert_eq!(summary[2], ("user.grant.delete", Some(serde_json::json!({ "routes": 500 })), None));
        assert_eq!(summary[3].0, "user.plan.set");
        assert_eq!(summary[3].2, Some(serde_json::json!({ "plan_id": plan.id })));
        assert!(entries.iter().all(|e| e.actor_id == "admin" && e.target_type == "user"));

        // Over an unlimited grant: null, unlike no grant at all.
        repo.set_grant(&user, EntitlementKey::Workspaces, EntitlementValue::Limit(None), &admin()).await.unwrap();
        repo.set_grant(&user, EntitlementKey::Workspaces, EntitlementValue::Limit(Some(3)), &admin()).await.unwrap();
        let entries = audit_of(&pool, &user).await;
        assert_eq!(entries[4].before, Some(serde_json::json!({})));
        assert_eq!(entries[5].before, Some(serde_json::json!({ "workspaces": null })));

        let created = audit_of(&pool, &plan.id.to_string()).await;
        assert_eq!(created.len(), 1);
        assert_eq!(created[0].action, "plan.create");
        assert_eq!(created[0].after.as_ref().unwrap()["key"], plan.key.as_str());
    }

    #[tokio::test]
    #[ignore = "needs PostgreSQL"]
    async fn a_change_whose_entry_cannot_be_stored_is_not_applied() {
        let pool = test_pool().await;
        let repo = PgPlanRepository::new(pool.clone());
        let user = insert_user(&pool).await;
        // Longer than the actor column allows, so recording fails.
        let unrecordable = Actor::new("a".repeat(300), None);

        assert!(repo.set_grant(&user, EntitlementKey::Routes, EntitlementValue::Limit(Some(9)), &unrecordable).await.is_err());
        assert!(repo.user_plan(&user).await.unwrap().unwrap().grants.is_empty(), "the grant was rolled back");
        assert_eq!(reconciles_queued(&pool, &user).await, 0);
        assert!(audit_of(&pool, &user).await.is_empty());
    }

    fn input(key: &str, is_default: bool) -> PlanInput {
        PlanInput {
            key: key.to_string(),
            name: key.to_string(),
            price: Some(PlanPrice { amount_cents: 500, currency: "EUR".into(), interval: BillingInterval::Month }),
            is_default,
            entitlements: BTreeMap::from([
                (EntitlementKey::Conversions, EntitlementValue::Flag(true)),
                (EntitlementKey::CustomDomains, EntitlementValue::Limit(None)),
            ]),
        }
    }

    async fn reconciles_queued(pool: &PgPool, user: &str) -> i64 {
        sqlx::query_scalar(
            "SELECT COUNT(*) FROM outbox_messages WHERE message_type = 'ReconcileEntitlements' AND payload LIKE $1",
        )
        .bind(format!("%{user}%"))
        .fetch_one(pool)
        .await
        .unwrap()
    }

    /// Restores the seeded `free` default after a test moved it.
    async fn restore_default(pool: &PgPool) {
        let mut tx = pool.begin().await.unwrap();
        sqlx::query("UPDATE plans SET is_default = FALSE WHERE key <> 'free'").execute(&mut *tx).await.unwrap();
        sqlx::query("UPDATE plans SET is_default = TRUE WHERE key = 'free'").execute(&mut *tx).await.unwrap();
        tx.commit().await.unwrap();
    }

    #[tokio::test]
    #[ignore = "needs PostgreSQL"]
    async fn plans_round_trip_and_keep_one_default() {
        let pool = test_pool().await;
        let repo = PgPlanRepository::new(pool.clone());
        let key = format!("p-{}", Uuid::new_v4());

        let guard = DEFAULT_PLAN.write().await;
        let plan = repo.create(&input(&key, true), &admin()).await.unwrap();
        assert!(plan.is_default);
        assert_eq!(plan.entitlements, input(&key, true).entitlements);
        assert_eq!(plan.price.as_ref().unwrap().currency, "EUR");
        let defaults = repo.list().await.unwrap().into_iter().filter(|p| p.is_default).count();
        assert_eq!(defaults, 1, "the previous default was unset");

        let err = repo.update(plan.id, &input(&key, false), None, &admin()).await.unwrap_err();
        assert_eq!(err.code, ErrorCode::ValidationError, "a default cannot just be unset");
        assert_eq!(repo.create(&input(&key, false), &admin()).await.unwrap_err().code, ErrorCode::Conflict);

        restore_default(&pool).await;
        drop(guard);
        repo.delete(plan.id, &admin()).await.unwrap();
        assert!(repo.get(plan.id).await.unwrap().is_none());
    }

    #[tokio::test]
    #[ignore = "needs PostgreSQL"]
    async fn refuses_to_delete_default_or_plan_in_use() {
        let pool = test_pool().await;
        let repo = PgPlanRepository::new(pool.clone());
        let guard = DEFAULT_PLAN.read().await;
        let default = repo.list().await.unwrap().into_iter().find(|p| p.is_default).unwrap();
        assert_eq!(repo.delete(default.id, &admin()).await.unwrap_err().code, ErrorCode::Conflict);
        drop(guard);

        let plan = repo.create(&input(&format!("p-{}", Uuid::new_v4()), false), &admin()).await.unwrap();
        let user = insert_user(&pool).await;
        repo.set_user_plan(&user, plan.id, &admin()).await.unwrap();
        assert_eq!(repo.delete(plan.id, &admin()).await.unwrap_err().code, ErrorCode::Conflict);
    }

    #[tokio::test]
    #[ignore = "needs PostgreSQL"]
    async fn assignments_and_grants_queue_reconciles() {
        let pool = test_pool().await;
        let repo = PgPlanRepository::new(pool.clone());
        let user = insert_user(&pool).await;
        let plan = repo.create(&input(&format!("p-{}", Uuid::new_v4()), false), &admin()).await.unwrap();

        repo.set_user_plan(&user, plan.id, &admin()).await.unwrap();
        assert_eq!(reconciles_queued(&pool, &user).await, 1);
        assert_eq!(repo.user_plan(&user).await.unwrap().unwrap().plan.id, plan.id);

        let grant = repo.set_grant(&user, EntitlementKey::CustomDomains, EntitlementValue::Limit(Some(10)), &admin()).await.unwrap();
        assert_eq!(grant.value, EntitlementValue::Limit(Some(10)));
        repo.set_grant(&user, EntitlementKey::CustomDomains, EntitlementValue::Limit(Some(7)), &admin()).await.unwrap();
        let grants = repo.user_plan(&user).await.unwrap().unwrap().grants;
        assert_eq!(grants.len(), 1);
        assert_eq!(grants[0].value, EntitlementValue::Limit(Some(7)));
        assert_eq!(reconciles_queued(&pool, &user).await, 3);

        assert!(repo.delete_grant(&user, EntitlementKey::CustomDomains, &admin()).await.unwrap());
        assert!(!repo.delete_grant(&user, EntitlementKey::CustomDomains, &admin()).await.unwrap());
        assert_eq!(reconciles_queued(&pool, &user).await, 4, "a no-op delete queues nothing");

        let mut changed = input(&plan.key, false);
        changed.entitlements.insert(EntitlementKey::Workspaces, EntitlementValue::Limit(Some(2)));
        repo.update(plan.id, &changed, None, &admin()).await.unwrap();
        assert_eq!(reconciles_queued(&pool, &user).await, 5, "plan edits fan out to its users");

        assert_eq!(repo.set_user_plan("nobody", plan.id, &admin()).await.unwrap_err().code, ErrorCode::NotFound);
        assert_eq!(repo.set_user_plan(&user, Uuid::new_v4(), &admin()).await.unwrap_err().code, ErrorCode::NotFound);
        assert!(repo.user_plan("nobody").await.unwrap().is_none());
    }

    /// A plan with `values`, and `n` users on it.
    async fn plan_with_users(pool: &PgPool, values: &[(EntitlementKey, EntitlementValue)], n: usize) -> (Plan, Vec<String>) {
        let repo = PgPlanRepository::new(pool.clone());
        let new = PlanInput {
            entitlements: values.iter().copied().collect(),
            ..input(&format!("p-{}", Uuid::new_v4()), false)
        };
        let plan = repo.create(&new, &admin()).await.unwrap();
        let mut users = Vec::new();
        for _ in 0..n {
            let user = Uuid::new_v4().to_string();
            sqlx::query("INSERT INTO users (id, email, plan_id) VALUES ($1, $2, $3)")
                .bind(&user).bind(format!("{user}@example.test")).bind(plan.id)
                .execute(pool).await.unwrap();
            users.push(user);
        }
        (plan, users)
    }

    fn edit(plan: &Plan) -> PlanInput {
        PlanInput {
            key: plan.key.clone(),
            name: plan.name.clone(),
            price: plan.price.clone(),
            is_default: plan.is_default,
            entitlements: plan.entitlements.clone(),
        }
    }

    #[tokio::test]
    #[ignore = "needs PostgreSQL"]
    async fn a_plans_key_is_fixed() {
        let pool = test_pool().await;
        let repo = PgPlanRepository::new(pool.clone());
        let (plan, _) = plan_with_users(&pool, &[], 0).await;

        let renamed = PlanInput { key: format!("{}-x", plan.key), name: "New".into(), ..edit(&plan) };
        let err = repo.update(plan.id, &renamed, None, &admin()).await.unwrap_err();
        assert_eq!(err.code, ErrorCode::ValidationError);
        assert!(err.message.contains("cannot be changed"), "{}", err.message);
        let stored = repo.get(plan.id).await.unwrap().unwrap();
        assert_eq!((stored.key, stored.name), (plan.key.clone(), plan.name.clone()));

        let saved = repo.update(plan.id, &PlanInput { name: "New".into(), ..edit(&plan) }, None, &admin()).await.unwrap();
        assert_eq!((saved.key, saved.name), (plan.key, "New".to_string()));
        assert_eq!(
            repo.update(Uuid::new_v4(), &renamed, None, &admin()).await.unwrap_err().code,
            ErrorCode::NotFound
        );
    }

    #[tokio::test]
    #[ignore = "needs PostgreSQL"]
    async fn outdated_edits_are_refused() {
        let pool = test_pool().await;
        let repo = PgPlanRepository::new(pool.clone());
        let (opened, _) = plan_with_users(&pool, &[(EntitlementKey::Routes, EntitlementValue::Limit(Some(50)))], 0).await;

        let mut first = edit(&opened);
        first.entitlements.insert(EntitlementKey::Routes, EntitlementValue::Limit(Some(20)));
        let saved = repo.update(opened.id, &first, Some(opened.updated_at), &admin()).await.unwrap();
        assert!(saved.updated_at > opened.updated_at);

        let second = PlanInput { name: "Second".into(), ..edit(&opened) };
        let err = repo.update(opened.id, &second, Some(opened.updated_at), &admin()).await.unwrap_err();
        assert_eq!(err.code, ErrorCode::Conflict);
        let stored = repo.get(opened.id).await.unwrap().unwrap();
        assert_eq!(stored.name, opened.name);
        assert_eq!(stored.entitlements, first.entitlements, "the first edit stays");
        assert_eq!(audit_of(&pool, &opened.id.to_string()).await.len(), 2, "a refused edit is not recorded");

        repo.update(opened.id, &second, None, &admin()).await.unwrap();

        // Two at the same moment, from the same version: one wins, and its
        // audit entry starts from what was stored.
        let current = repo.get(opened.id).await.unwrap().unwrap();
        let (a, b) = (PlanInput { name: "A".into(), ..edit(&current) }, PlanInput { name: "B".into(), ..edit(&current) });
        let by = admin();
        let (a, b) = tokio::join!(
            repo.update(opened.id, &a, Some(current.updated_at), &by),
            repo.update(opened.id, &b, Some(current.updated_at), &by),
        );
        assert_eq!([&a, &b].iter().filter(|r| r.is_ok()).count(), 1);
        assert_eq!(a.err().or(b.err()).unwrap().code, ErrorCode::Conflict);
        let entries = audit_of(&pool, &opened.id.to_string()).await;
        assert_eq!(entries.last().unwrap().before.as_ref().unwrap()["name"], "Second");
    }

    #[tokio::test]
    #[ignore = "needs PostgreSQL"]
    async fn a_new_default_outdates_open_edits_of_the_old_one() {
        let pool = test_pool().await;
        let repo = PgPlanRepository::new(pool.clone());
        let (plan, _) = plan_with_users(&pool, &[], 0).await;
        let (other, _) = plan_with_users(&pool, &[], 0).await;

        let guard = DEFAULT_PLAN.write().await;
        let default = |plan: &Plan| PlanInput { is_default: true, ..edit(plan) };
        let opened = repo.update(plan.id, &default(&plan), None, &admin()).await.unwrap();
        repo.update(other.id, &default(&other), None, &admin()).await.unwrap();
        let outdated = repo.update(plan.id, &default(&opened), Some(opened.updated_at), &admin()).await;
        // Two at once end with one default, not with an error.
        let (a, b, by) = (default(&plan), default(&other), admin());
        let both = tokio::join!(repo.update(plan.id, &a, None, &by), repo.update(other.id, &b, None, &by));
        let defaults = repo.list().await.unwrap().into_iter().filter(|p| p.is_default).count();
        restore_default(&pool).await;
        drop(guard);

        assert_eq!(outdated.unwrap_err().code, ErrorCode::Conflict);
        assert!(both.0.is_ok() && both.1.is_ok());
        assert_eq!(defaults, 1);
    }

    #[tokio::test]
    #[ignore = "needs PostgreSQL"]
    async fn users_are_rechecked_only_when_a_value_changes() {
        let pool = test_pool().await;
        let repo = PgPlanRepository::new(pool.clone());
        let (plan, users) = plan_with_users(&pool, &[(EntitlementKey::Routes, EntitlementValue::Limit(Some(50)))], 2).await;

        let mut same = PlanInput { name: "New".into(), price: None, ..edit(&plan) };
        repo.update(plan.id, &same, None, &admin()).await.unwrap();
        // Off and zero are what a missing key means.
        same.entitlements.insert(EntitlementKey::Mcp, EntitlementValue::Flag(false));
        same.entitlements.insert(EntitlementKey::Workspaces, EntitlementValue::Limit(Some(0)));
        repo.update(plan.id, &same, None, &admin()).await.unwrap();
        let guard = DEFAULT_PLAN.write().await;
        repo.update(plan.id, &PlanInput { is_default: true, ..same.clone() }, None, &admin()).await.unwrap();
        restore_default(&pool).await;
        drop(guard);
        for user in &users {
            assert_eq!(reconciles_queued(&pool, user).await, 0);
        }

        same.entitlements.insert(EntitlementKey::Routes, EntitlementValue::Limit(None));
        repo.update(plan.id, &same, None, &admin()).await.unwrap();
        for user in &users {
            assert_eq!(reconciles_queued(&pool, user).await, 1);
        }
    }

    #[tokio::test]
    #[ignore = "needs PostgreSQL"]
    async fn users_are_counted_per_plan() {
        let pool = test_pool().await;
        let repo = PgPlanRepository::new(pool.clone());
        let (plan, _) = plan_with_users(&pool, &[], 3).await;
        let (empty, _) = plan_with_users(&pool, &[], 0).await;
        let counts = repo.user_counts().await.unwrap();
        assert_eq!(counts.get(&plan.id), Some(&3));
        assert_eq!(counts.get(&empty.id), None);
    }

    const OPEN: [(EntitlementKey, EntitlementValue); 8] = [
        (EntitlementKey::Conversions, EntitlementValue::Flag(true)),
        (EntitlementKey::Mcp, EntitlementValue::Flag(true)),
        (EntitlementKey::Api, EntitlementValue::Flag(true)),
        (EntitlementKey::CustomDomains, EntitlementValue::Limit(None)),
        (EntitlementKey::Workspaces, EntitlementValue::Limit(None)),
        (EntitlementKey::WorkspaceMembers, EntitlementValue::Limit(None)),
        (EntitlementKey::Routes, EntitlementValue::Limit(None)),
        (EntitlementKey::MonthlyClicks, EntitlementValue::Limit(None)),
    ];

    /// The plan's values with some replaced.
    fn with(plan: &Plan, changes: &[(EntitlementKey, EntitlementValue)]) -> Values {
        let mut values = plan.entitlements.clone();
        values.extend(changes.iter().copied());
        values
    }

    async fn set_domain(pool: &PgPool, route: Uuid, domain: Uuid) {
        sqlx::query("UPDATE routes SET domain_id = $2 WHERE id = $1").bind(route).bind(domain).execute(pool).await.unwrap();
    }

    async fn insert_member(pool: &PgPool, workspace: Uuid, age_days: i32) {
        let member = insert_user(pool).await;
        sqlx::query(
            "INSERT INTO user_workspaces (id, user_id, workspace_id, role, plan_order) \
             VALUES ($1, $2, $3, 'Member', NOW() - make_interval(days => $4))",
        )
        .bind(Uuid::new_v4()).bind(member).bind(workspace).bind(age_days)
        .execute(pool).await.unwrap();
    }

    async fn insert_conversion(pool: &PgPool, workspace: Uuid) {
        sqlx::query(
            "INSERT INTO conversions (id, workspace_id, name, public_key, secret_hash, currency, window_days, counting, created_by) \
             VALUES ($1, $2, 'c', $3, 'h', 'EUR', 30, 'first', 'x')",
        )
            .bind(Uuid::new_v4()).bind(workspace).bind(Uuid::new_v4().simple().to_string())
            .execute(pool).await.unwrap();
    }

    /// Saves nothing but does what the re-check after a save would.
    async fn reconcile_all(repo: &PgPlanRepository, values: &Values, users: &[String]) -> ResourceCounts {
        let mut changed = ResourceCounts::default();
        for user in users {
            let grants = repo.user_plan(user).await.unwrap().unwrap().grants;
            let grants = grants.into_iter().map(|g| (g.key, g.value)).collect();
            let c = repo.apply_suspensions(user, &Entitlements::resolve("t", values, &grants)).await.unwrap();
            changed.routes += c.routes.len() as u64;
            changed.domains += c.domains.len() as u64;
            changed.workspaces += c.workspaces.len() as u64;
            changed.members += c.memberships.len() as u64;
            changed.conversions += c.conversions.len() as u64;
        }
        changed
    }

    /// How many of `routes` redirect.
    async fn redirecting(pool: &PgPool, routes: &[Uuid]) -> u64 {
        let n: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM routes r LEFT JOIN route_domains d ON d.id = r.domain_id \
             WHERE r.id = ANY($1) AND r.status = 'Active' AND r.admin_blocked_at IS NULL \
               AND NOT r.suspended_by_plan AND NOT COALESCE(d.suspended_by_plan, FALSE)",
        )
        .bind(routes).fetch_one(pool).await.unwrap();
        n as u64
    }

    #[tokio::test]
    #[ignore = "needs PostgreSQL"]
    async fn preview_counts_routes_and_respects_grants() {
        let pool = test_pool().await;
        let repo = PgPlanRepository::new(pool.clone());
        let (plan, users) = plan_with_users(&pool, &OPEN, 4).await;
        // The first has 5 routes, the second 5 and a grant, the third 2, the fourth none.
        for (user, n) in users.iter().zip([5, 5, 2, 0]) {
            let ws = owned_workspace(&pool, user, "System").await;
            for i in 0..n {
                insert_owned_route(&pool, ws, user, 20 - i, i == 0).await;
            }
        }
        repo.set_grant(&users[1], EntitlementKey::Routes, EntitlementValue::Limit(Some(500)), &admin()).await.unwrap();

        let lowered = with(&plan, &[(EntitlementKey::Routes, EntitlementValue::Limit(Some(3)))]);
        let impact = repo.preview(plan.id, &lowered).await.unwrap();
        assert_eq!((impact.users, impact.affected_users), (4, 1));
        assert_eq!(impact.suspends, ResourceCounts { routes: 2, ..Default::default() });
        assert_eq!(impact.restores, ResourceCounts::default());
        assert_eq!((impact.routes_stopping, impact.routes_starting), (2, 0));

        // Nothing was stored.
        assert_eq!(repo.route_usage(&users[0]).await.unwrap(), ResourceUsage { used: 5, suspended: 0 });
        assert_eq!(repo.get(plan.id).await.unwrap().unwrap().entitlements, plan.entitlements);
        assert_eq!(audit_of(&pool, &plan.id.to_string()).await.len(), 1, "only its creation");
        assert_eq!(reconciles_queued(&pool, &users[0]).await, 0);

        reconcile_all(&repo, &lowered, &users).await;
        repo.update(plan.id, &PlanInput { entitlements: lowered, ..edit(&plan) }, None, &admin()).await.unwrap();
        let raised = with(&plan, &[(EntitlementKey::Routes, EntitlementValue::Limit(Some(4)))]);
        let impact = repo.preview(plan.id, &raised).await.unwrap();
        assert_eq!(impact.restores, ResourceCounts { routes: 1, ..Default::default() });
        assert_eq!((impact.affected_users, impact.routes_stopping, impact.routes_starting), (1, 0, 1));
    }

    #[tokio::test]
    #[ignore = "needs PostgreSQL"]
    async fn preview_counts_routes_on_suspended_domains_once() {
        let pool = test_pool().await;
        let repo = PgPlanRepository::new(pool.clone());
        let (plan, users) = plan_with_users(&pool, &OPEN, 1).await;
        let (owner, outsider) = (&users[0], insert_user(&pool).await);
        let ws = owned_workspace(&pool, owner, "System").await;
        let elsewhere = owned_workspace(&pool, &outsider, "System").await;
        let domains = insert_domains(&pool, owner, 2).await;
        let mut routes = Vec::new();
        for i in 0..5 {
            let route = insert_owned_route(&pool, ws, owner, 20 - i, false).await;
            set_domain(&pool, route, domains[1]).await;
            routes.push(route);
        }
        // On the same domain, in a workspace of someone on another plan.
        let foreign = insert_owned_route(&pool, elsewhere, &outsider, 1, false).await;
        set_domain(&pool, foreign, domains[1]).await;
        // Stopped for another reason already.
        sqlx::query("UPDATE routes SET admin_blocked_at = NOW() WHERE id = $1").bind(routes[4]).execute(&pool).await.unwrap();
        sqlx::query("UPDATE routes SET status = 'Blocked' WHERE id = $1").bind(routes[3]).execute(&pool).await.unwrap();

        let one_domain = (EntitlementKey::CustomDomains, EntitlementValue::Limit(Some(1)));
        let impact = repo.preview(plan.id, &with(&plan, &[one_domain])).await.unwrap();
        assert_eq!(impact.suspends, ResourceCounts { domains: 1, ..Default::default() });
        assert_eq!(impact.routes_stopping, 4, "three of the owner's and one of someone else's");

        let both = with(&plan, &[one_domain, (EntitlementKey::Routes, EntitlementValue::Limit(Some(2)))]);
        let impact = repo.preview(plan.id, &both).await.unwrap();
        assert_eq!(impact.suspends, ResourceCounts { domains: 1, routes: 3, ..Default::default() });
        assert_eq!(impact.routes_stopping, 4, "counted once");

        let routes_only = with(&plan, &[(EntitlementKey::Routes, EntitlementValue::Limit(Some(2)))]);
        let impact = repo.preview(plan.id, &routes_only).await.unwrap();
        assert_eq!((impact.suspends.routes, impact.routes_stopping), (3, 1), "two of them are stopped already");

        sqlx::query("UPDATE users SET blocked_at = NOW() WHERE id = $1").bind(owner).execute(&pool).await.unwrap();
        let impact = repo.preview(plan.id, &both).await.unwrap();
        assert_eq!(impact.routes_stopping, 1, "a blocked owner's routes are stopped already");
    }

    #[tokio::test]
    #[ignore = "needs PostgreSQL"]
    async fn preview_counts_features_and_ignores_what_does_not_change() {
        let pool = test_pool().await;
        let repo = PgPlanRepository::new(pool.clone());
        let (plan, users) = plan_with_users(&pool, &OPEN, 3).await;
        let ws = owned_workspace(&pool, &users[0], "System").await;
        insert_conversion(&pool, ws).await;
        repo.set_grant(&users[2], EntitlementKey::Mcp, EntitlementValue::Flag(true), &admin()).await.unwrap();

        let off = with(
            &plan,
            &[
                (EntitlementKey::Mcp, EntitlementValue::Flag(false)),
                (EntitlementKey::Api, EntitlementValue::Flag(false)),
                (EntitlementKey::Conversions, EntitlementValue::Flag(false)),
            ],
        );
        let impact = repo.preview(plan.id, &off).await.unwrap();
        assert_eq!(impact.losing, FeatureCounts { conversions: 3, mcp: 2, api: 3 });
        assert_eq!(impact.gaining, FeatureCounts::default());
        assert_eq!(impact.suspends, ResourceCounts { conversions: 1, ..Default::default() });
        assert_eq!(impact.affected_users, 3);

        let nothing = PlanImpact { users: 3, ..Default::default() };
        assert_eq!(repo.preview(plan.id, &plan.entitlements).await.unwrap(), nothing);
        let clicks = with(&plan, &[(EntitlementKey::MonthlyClicks, EntitlementValue::Limit(Some(1)))]);
        assert_eq!(repo.preview(plan.id, &clicks).await.unwrap(), nothing);

        let (empty, _) = plan_with_users(&pool, &[], 0).await;
        assert_eq!(repo.preview(empty.id, &off).await.unwrap(), PlanImpact::default());
        assert_eq!(repo.preview(Uuid::new_v4(), &off).await.unwrap_err().code, ErrorCode::NotFound);
    }

    /// Lowers and then raises the values for a mixed set of users: each
    /// preview must equal what the re-check changes.
    #[tokio::test]
    #[ignore = "needs PostgreSQL"]
    async fn preview_equals_what_the_recheck_does() {
        let pool = test_pool().await;
        let repo = PgPlanRepository::new(pool.clone());
        let (plan, users) = plan_with_users(&pool, &OPEN, 4).await;
        let mut routes = Vec::new();
        for (u, user) in users.iter().enumerate() {
            let personal = owned_workspace(&pool, user, "System").await;
            let domains = insert_domains(&pool, user, u as i64 + 1).await;
            for t in 0..u {
                let team = owned_workspace(&pool, user, "User").await;
                insert_conversion(&pool, team).await;
                for m in 0..t + 2 {
                    insert_member(&pool, team, m as i32).await;
                }
            }
            for i in 0..4 + u {
                let route = insert_owned_route(&pool, personal, user, 30 - i as i32, i == 1).await;
                set_domain(&pool, route, domains[i % domains.len()]).await;
                routes.push(route);
            }
        }
        repo.set_grant(&users[1], EntitlementKey::Routes, EntitlementValue::Limit(None), &admin()).await.unwrap();
        repo.set_grant(&users[2], EntitlementKey::CustomDomains, EntitlementValue::Limit(Some(2)), &admin()).await.unwrap();
        repo.set_grant(&users[3], EntitlementKey::Conversions, EntitlementValue::Flag(true), &admin()).await.unwrap();

        let limit = |n| EntitlementValue::Limit(Some(n));
        let low = with(
            &plan,
            &[
                (EntitlementKey::Routes, limit(3)),
                (EntitlementKey::CustomDomains, limit(1)),
                (EntitlementKey::Workspaces, limit(1)),
                (EntitlementKey::WorkspaceMembers, limit(1)),
                (EntitlementKey::Conversions, EntitlementValue::Flag(false)),
            ],
        );
        let middle = with(&plan, &[(EntitlementKey::Routes, limit(5)), (EntitlementKey::CustomDomains, limit(2))]);
        let zero = Values::new();
        let mut current = plan.clone();
        for (step, values) in [low, middle, zero, plan.entitlements.clone()].into_iter().enumerate() {
            if step == 1 {
                // An owner's own choice of what stays active is followed.
                let (off, on): (Uuid, Uuid) = sqlx::query_as(
                    "SELECT (SELECT id FROM route_domains WHERE owner_id = $1 AND suspended_by_plan LIMIT 1), \
                            (SELECT id FROM route_domains WHERE owner_id = $1 AND NOT suspended_by_plan LIMIT 1)",
                )
                .bind(&users[3]).fetch_one(&pool).await.unwrap();
                repo.swap(&users[3], SuspendableKind::Domain, off, on).await.unwrap();
                reconcile_all(&repo, &current.entitlements, &users).await;
            }
            let impact = repo.preview(plan.id, &values).await.unwrap();
            let before = redirecting(&pool, &routes).await;
            current = repo.update(plan.id, &PlanInput { entitlements: values, ..edit(&current) }, None, &admin()).await.unwrap();
            let changed = reconcile_all(&repo, &current.entitlements, &users).await;
            let after = redirecting(&pool, &routes).await;

            let (s, r) = (impact.suspends, impact.restores);
            let previewed = ResourceCounts {
                routes: s.routes + r.routes,
                domains: s.domains + r.domains,
                workspaces: s.workspaces + r.workspaces,
                members: s.members + r.members,
                conversions: s.conversions + r.conversions,
            };
            assert_eq!(previewed, changed, "step {step}");
            assert_ne!(changed, ResourceCounts::default(), "step {step} changes something");
            assert_eq!(before + impact.routes_starting - impact.routes_stopping, after, "step {step}");
        }
        // All are back, except 2 of 6 on the third domain of the user granted only 2.
        assert_eq!(redirecting(&pool, &routes).await, routes.len() as u64 - 2);
    }

    #[tokio::test]
    #[ignore = "needs PostgreSQL"]
    async fn usage_excludes_shared_domains_personal_workspace_and_owner() {
        let pool = test_pool().await;
        let repo = PgPlanRepository::new(pool.clone());
        let user = insert_user(&pool).await;
        let member = insert_user(&pool).await;

        for (shared, suspended) in [(false, false), (false, true), (true, false)] {
            sqlx::query(
                "INSERT INTO route_domains (id, name, owner_id, is_shared, suspended_by_plan) VALUES ($1, $2, $3, $4, $5)",
            )
            .bind(Uuid::new_v4()).bind(format!("{}.test", Uuid::new_v4())).bind(&user).bind(shared).bind(suspended)
            .execute(&pool).await.unwrap();
        }
        assert_eq!(repo.domain_usage(&user).await.unwrap(), ResourceUsage { used: 2, suspended: 1 });

        let mut team = Uuid::nil();
        for kind in ["System", "User"] {
            let ws = Uuid::new_v4();
            sqlx::query("INSERT INTO workspaces (id, name, type) VALUES ($1, 'w', $2)").bind(ws).bind(kind).execute(&pool).await.unwrap();
            sqlx::query("INSERT INTO user_workspaces (id, user_id, workspace_id, role) VALUES ($1, $2, $3, 'Owner')")
                .bind(Uuid::new_v4()).bind(&user).bind(ws).execute(&pool).await.unwrap();
            team = ws;
        }
        assert_eq!(repo.workspace_usage(&user).await.unwrap(), ResourceUsage { used: 1, suspended: 0 });
        assert_eq!(repo.workspace_usage(&member).await.unwrap(), ResourceUsage::default());

        sqlx::query("INSERT INTO user_workspaces (id, user_id, workspace_id, role, suspended_by_plan) VALUES ($1, $2, $3, 'Member', TRUE)")
            .bind(Uuid::new_v4()).bind(&member).bind(team).execute(&pool).await.unwrap();
        for (email, status, days) in [("a@x.test", "Pending", 7), ("b@x.test", "Pending", -1), ("c@x.test", "Declined", 7)] {
            sqlx::query(
                "INSERT INTO workspace_invitations (id, workspace_id, invited_email, invited_by, token_hash, status, expires_at) \
                 VALUES ($1, $2, $3, 'x', $4, $5, NOW() + make_interval(days => $6))",
            )
            .bind(Uuid::new_v4()).bind(team).bind(email).bind(Uuid::new_v4().to_string()).bind(status).bind(days)
            .execute(&pool).await.unwrap();
        }
        assert_eq!(repo.member_usage(team).await.unwrap(), ResourceUsage { used: 2, suspended: 1 });
    }

    pub(crate) async fn owned_workspace(pool: &PgPool, owner: &str, kind: &str) -> Uuid {
        let ws = Uuid::new_v4();
        sqlx::query("INSERT INTO workspaces (id, name, type) VALUES ($1, 'w', $2)").bind(ws).bind(kind).execute(pool).await.unwrap();
        sqlx::query("INSERT INTO user_workspaces (id, user_id, workspace_id, role) VALUES ($1, $2, $3, 'Owner')")
            .bind(Uuid::new_v4()).bind(owner).bind(ws).execute(pool).await.unwrap();
        ws
    }

    /// A main route (and optionally a variant of it) in `workspace`, created
    /// `age_days` ago.
    async fn insert_owned_route(pool: &PgPool, workspace: Uuid, owner: &str, age_days: i32, variant: bool) -> Uuid {
        let id = Uuid::new_v4();
        let link = id.to_string();
        let switches: &[&str] = if variant { &["main", "b"] } else { &["main"] };
        for switch in switches {
            let row = if *switch == "main" { id } else { Uuid::new_v4() };
            sqlx::query(
                "INSERT INTO routes (id, switch, link, plan_order) VALUES ($1, $2, $3, NOW() - make_interval(days => $4))",
            )
            .bind(row).bind(*switch).bind(&link).bind(age_days)
            .execute(pool).await.unwrap();
            sqlx::query("INSERT INTO route_properties (id, route_id, workspace_id, owner_id) VALUES ($1, $2, $3, $4)")
                .bind(Uuid::new_v4()).bind(row).bind(workspace).bind(owner)
                .execute(pool).await.unwrap();
        }
        id
    }

    #[tokio::test]
    #[ignore = "needs PostgreSQL"]
    async fn route_usage_counts_main_routes_across_owned_workspaces() {
        let pool = test_pool().await;
        let repo = PgPlanRepository::new(pool.clone());
        let owner = insert_user(&pool).await;
        let other = insert_user(&pool).await;
        let personal = owned_workspace(&pool, &owner, "System").await;
        let team = owned_workspace(&pool, &owner, "User").await;
        let elsewhere = owned_workspace(&pool, &other, "User").await;

        insert_owned_route(&pool, personal, &owner, 3, true).await;
        let suspended = insert_owned_route(&pool, team, &owner, 2, false).await;
        sqlx::query("UPDATE routes SET suspended_by_plan = TRUE WHERE id = $1").bind(suspended).execute(&pool).await.unwrap();
        insert_owned_route(&pool, team, &owner, 1, false).await;
        insert_owned_route(&pool, elsewhere, &other, 1, false).await;

        assert_eq!(repo.route_usage(&owner).await.unwrap(), ResourceUsage { used: 3, suspended: 1 });
        assert_eq!(repo.route_usage(&other).await.unwrap(), ResourceUsage { used: 1, suspended: 0 });
    }

    fn route_limit(routes: Option<u64>) -> Entitlements {
        let values = BTreeMap::from([
            (EntitlementKey::CustomDomains, EntitlementValue::Limit(None)),
            (EntitlementKey::Workspaces, EntitlementValue::Limit(None)),
            (EntitlementKey::WorkspaceMembers, EntitlementValue::Limit(None)),
            (EntitlementKey::Conversions, EntitlementValue::Flag(true)),
            (EntitlementKey::Routes, EntitlementValue::Limit(routes)),
        ]);
        Entitlements::resolve("t", &values, &BTreeMap::new())
    }

    #[tokio::test]
    #[ignore = "needs PostgreSQL"]
    async fn route_downgrade_suspends_newest_and_upgrade_restores() {
        let pool = test_pool().await;
        let repo = PgPlanRepository::new(pool.clone());
        let owner = insert_user(&pool).await;
        let personal = owned_workspace(&pool, &owner, "System").await;
        let team = owned_workspace(&pool, &owner, "User").await;
        // 8 routes, oldest first, alternating workspaces; the first has a variant.
        let mut ids = Vec::new();
        for i in 0..8 {
            let ws = if i % 2 == 0 { personal } else { team };
            ids.push(insert_owned_route(&pool, ws, &owner, 20 - i, i == 0).await);
        }
        let suspended = || async {
            sqlx::query_scalar::<_, Uuid>(
                "SELECT r.id FROM routes r WHERE r.id = ANY($1) AND r.suspended_by_plan ORDER BY r.plan_order",
            )
            .bind(&ids)
            .fetch_all(&pool)
            .await
            .unwrap()
        };

        let changes = repo.apply_suspensions(&owner, &route_limit(Some(5))).await.unwrap();
        assert_eq!(changes.routes.len(), 3);
        assert_eq!(suspended().await, ids[5..].to_vec(), "the newest three");
        for id in &ids[5..] {
            let queued: i64 = sqlx::query_scalar(
                "SELECT COUNT(*) FROM outbox_messages WHERE message_type = 'SyncRoute' AND payload LIKE $1",
            )
            .bind(format!("%{id}%")).fetch_one(&pool).await.unwrap();
            assert_eq!(queued, 1, "each changed route is queued to re-send");
        }
        let variants: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM routes WHERE switch <> 'main' AND suspended_by_plan AND link = $1",
        )
        .bind(ids[0].to_string()).fetch_one(&pool).await.unwrap();
        assert_eq!(variants, 0, "variants are not ranked");

        let again = repo.apply_suspensions(&owner, &route_limit(Some(5))).await.unwrap();
        assert!(again.routes.is_empty(), "idempotent");

        let restored = repo.apply_suspensions(&owner, &route_limit(None)).await.unwrap();
        assert_eq!(restored.routes.len(), 3);
        assert!(suspended().await.is_empty());
    }

    fn limits(domains: Option<u64>, conversions: bool) -> Entitlements {
        let values = BTreeMap::from([
            (EntitlementKey::CustomDomains, EntitlementValue::Limit(domains)),
            (EntitlementKey::Workspaces, EntitlementValue::Limit(None)),
            (EntitlementKey::WorkspaceMembers, EntitlementValue::Limit(None)),
            (EntitlementKey::Conversions, EntitlementValue::Flag(conversions)),
            (EntitlementKey::Routes, EntitlementValue::Limit(None)),
        ]);
        Entitlements::resolve("t", &values, &BTreeMap::new())
    }

    /// Domains created a day apart, oldest first.
    async fn insert_domains(pool: &PgPool, owner: &str, n: i64) -> Vec<Uuid> {
        let mut ids = Vec::new();
        for i in 0..n {
            let id = Uuid::new_v4();
            sqlx::query(
                "INSERT INTO route_domains (id, name, owner_id, plan_order) \
                 VALUES ($1, $2, $3, NOW() - make_interval(days => $4))",
            )
            .bind(id).bind(format!("{id}.test")).bind(owner).bind((n - i) as i32)
            .execute(pool).await.unwrap();
            ids.push(id);
        }
        ids
    }

    async fn suspended_domains(pool: &PgPool, owner: &str) -> Vec<Uuid> {
        sqlx::query_scalar("SELECT id FROM route_domains WHERE owner_id = $1 AND suspended_by_plan ORDER BY plan_order")
            .bind(owner).fetch_all(pool).await.unwrap()
    }

    #[tokio::test]
    #[ignore = "needs PostgreSQL"]
    async fn downgrade_suspends_newest_and_upgrade_restores() {
        let pool = test_pool().await;
        let repo = PgPlanRepository::new(pool.clone());
        let owner = insert_user(&pool).await;
        let ids = insert_domains(&pool, &owner, 4).await;

        let changes = repo.apply_suspensions(&owner, &limits(Some(1), true)).await.unwrap();
        assert_eq!(changes.domains.len(), 3);
        assert_eq!(suspended_domains(&pool, &owner).await, ids[1..].to_vec(), "the oldest stays active");
        let syncs: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM outbox_messages WHERE message_type = 'SyncDomainRoutes' AND payload LIKE ANY($1)",
        )
        .bind(ids.iter().map(|id| format!("%{id}%")).collect::<Vec<_>>())
        .fetch_one(&pool).await.unwrap();
        assert_eq!(syncs, 3, "each changed domain's routes are re-sent");

        assert!(repo.apply_suspensions(&owner, &limits(Some(1), true)).await.unwrap().is_empty(), "a re-run changes nothing");

        let changes = repo.apply_suspensions(&owner, &limits(Some(5), true)).await.unwrap();
        assert_eq!(changes.domains.len(), 3);
        assert!(suspended_domains(&pool, &owner).await.is_empty());
        repo.apply_suspensions(&owner, &limits(Some(0), true)).await.unwrap();
        assert_eq!(suspended_domains(&pool, &owner).await.len(), 4);
        repo.apply_suspensions(&owner, &limits(None, true)).await.unwrap();
        assert!(suspended_domains(&pool, &owner).await.is_empty(), "unlimited restores all");
    }

    #[tokio::test]
    #[ignore = "needs PostgreSQL"]
    async fn swap_choice_survives_later_changes() {
        let pool = test_pool().await;
        let repo = PgPlanRepository::new(pool.clone());
        let owner = insert_user(&pool).await;
        let ids = insert_domains(&pool, &owner, 3).await; // January, March, June
        repo.apply_suspensions(&owner, &limits(Some(2), true)).await.unwrap();
        assert_eq!(suspended_domains(&pool, &owner).await, vec![ids[2]]);

        repo.swap(&owner, SuspendableKind::Domain, ids[2], ids[0]).await.unwrap();
        repo.apply_suspensions(&owner, &limits(Some(2), true)).await.unwrap();
        assert_eq!(suspended_domains(&pool, &owner).await, vec![ids[0]]);

        repo.apply_suspensions(&owner, &limits(Some(3), true)).await.unwrap();
        repo.apply_suspensions(&owner, &limits(Some(2), true)).await.unwrap();
        assert_eq!(suspended_domains(&pool, &owner).await, vec![ids[0]], "January is suspended again");

        // Both active, wrong order, or someone else's: refused.
        assert_eq!(repo.swap(&owner, SuspendableKind::Domain, ids[1], ids[2]).await.unwrap_err().code, ErrorCode::ValidationError);
        let other = insert_user(&pool).await;
        assert_eq!(repo.swap(&other, SuspendableKind::Domain, ids[0], ids[1]).await.unwrap_err().code, ErrorCode::NotFound);
    }

    #[tokio::test]
    #[ignore = "needs PostgreSQL"]
    async fn route_swap_resends_both_and_is_owner_only() {
        let pool = test_pool().await;
        let repo = PgPlanRepository::new(pool.clone());
        let owner = insert_user(&pool).await;
        let admin = insert_user(&pool).await;
        let team = owned_workspace(&pool, &owner, "User").await;
        sqlx::query("INSERT INTO user_workspaces (id, user_id, workspace_id, role) VALUES ($1, $2, $3, 'Admin')")
            .bind(Uuid::new_v4()).bind(&admin).bind(team).execute(&pool).await.unwrap();
        let ids = [
            insert_owned_route(&pool, team, &owner, 3, false).await,
            insert_owned_route(&pool, team, &owner, 2, false).await,
        ];
        repo.apply_suspensions(&owner, &route_limit(Some(1))).await.unwrap();

        // Someone other than the Owner, even an Admin of the workspace, cannot swap.
        let err = repo.swap(&admin, SuspendableKind::Route, ids[1], ids[0]).await.unwrap_err();
        assert_eq!(err.code, ErrorCode::NotFound);

        repo.swap(&owner, SuspendableKind::Route, ids[1], ids[0]).await.unwrap();
        let changes = repo.apply_suspensions(&owner, &route_limit(Some(1))).await.unwrap();
        assert_eq!(changes.routes.len(), 2, "both routes flip and are queued to re-send");
        let suspended: Vec<Uuid> = sqlx::query_scalar("SELECT id FROM routes WHERE id = ANY($1) AND suspended_by_plan")
            .bind(&ids[..]).fetch_all(&pool).await.unwrap();
        assert_eq!(suspended, vec![ids[0]]);
    }

    #[tokio::test]
    #[ignore = "needs PostgreSQL"]
    async fn conversions_are_suspended_without_touching_status() {
        use crate::domain::entities::{Conversion, ConversionStatus};
        use crate::domain::entities::conversion::tests::definition;
        use crate::domain::traits::{ConversionRepository, WorkspaceRepository};
        use crate::infrastructure::repositories::conversion_repo::tests::insert_route;
        use crate::infrastructure::repositories::{PgConversionRepository, PgWorkspaceRepository};

        let pool = test_pool().await;
        let repo = PgPlanRepository::new(pool.clone());
        let owner = insert_user(&pool).await;
        let ws = PgWorkspaceRepository::new(pool.clone())
            .create_owned(&crate::domain::entities::Workspace::new("w".into(), "User".into()), &owner, None)
            .await.unwrap();
        let route = insert_route(&pool, ws.id).await;
        let conversions = PgConversionRepository::new(pool.clone());
        let (mut paused, _) = Conversion::new(ws.id, definition(), owner.clone());
        conversions.create(&paused).await.unwrap();
        paused.status = ConversionStatus::Paused;
        let paused = conversions.save(&paused).await.unwrap();
        let (mut active, _) = Conversion::new(ws.id, definition(), owner.clone());
        conversions.create(&active).await.unwrap();
        active.status = ConversionStatus::Active;
        conversions.save(&active).await.unwrap();
        let tracked = || sqlx::query_scalar::<_, bool>("SELECT track_conversions FROM route_properties WHERE route_id = $1")
            .bind(route).fetch_one(&pool);
        assert!(tracked().await.unwrap());

        let changes = repo.apply_suspensions(&owner, &limits(None, false)).await.unwrap();
        assert_eq!(changes.conversions.len(), 2);
        assert!(!tracked().await.unwrap(), "suspended conversions stop click IDs");
        let read = conversions.get(ws.id, active.id).await.unwrap().unwrap();
        assert!(read.suspended_by_plan && read.status == ConversionStatus::Active && !read.is_live());

        repo.apply_suspensions(&owner, &limits(None, true)).await.unwrap();
        assert!(tracked().await.unwrap());
        assert_eq!(conversions.get(ws.id, paused.id).await.unwrap().unwrap().status, ConversionStatus::Paused, "the user's pause is kept");
    }

    // ── The migration that adds Agency and lowers Pro's limits ──

    /// A database of its own with the migrations before the Agency plan.
    async fn pool_before_agency() -> PgPool {
        pool_before(20240118000000).await
    }

    /// An own database with the migrations before `version`.
    pub(crate) async fn pool_before(version: i64) -> PgPool {
        let url = std::env::var("TEST_DATABASE_URL").unwrap();
        let name = format!("before_{version}_{}", Uuid::new_v4().simple());
        let server = PgPool::connect(&url).await.unwrap();
        sqlx::query(AssertSqlSafe(format!("CREATE DATABASE {name}"))).execute(&server).await.unwrap();
        let options = url.parse::<sqlx::postgres::PgConnectOptions>().unwrap().database(&name);
        let pool = PgPool::connect_with(options).await.unwrap();
        let mut before = sqlx::migrate!("./migrations");
        before.migrations = before.migrations.iter().filter(|m| m.version < version).cloned().collect();
        before.run(&pool).await.unwrap();
        pool
    }

    async fn add_agency(pool: &PgPool) {
        sqlx::migrate!("./migrations").run(pool).await.unwrap();
    }

    async fn plan_values(pool: &PgPool, key: &str) -> serde_json::Value {
        let plans = PgPlanRepository::new(pool.clone()).list().await.unwrap();
        let plan = plans.into_iter().find(|p| p.key == key).unwrap();
        let price = plan.price.map(|p| p.amount_cents);
        let values: serde_json::Map<_, _> =
            plan.entitlements.iter().map(|(k, v)| (k.as_str().to_string(), v.to_json())).collect();
        serde_json::json!({ "price": price, "default": plan.is_default, "values": values })
    }

    async fn insert_pro_user(pool: &PgPool) -> String {
        let user = insert_user(pool).await;
        sqlx::query("UPDATE users SET plan_id = (SELECT id FROM plans WHERE key = 'pro') WHERE id = $1")
            .bind(&user).execute(pool).await.unwrap();
        user
    }

    #[tokio::test]
    #[ignore = "needs PostgreSQL"]
    async fn a_new_installation_has_free_pro_and_agency() {
        let pool = pool_before_agency().await;
        add_agency(&pool).await;
        let plan = |price: Option<i64>, default: bool, paid: bool, [routes, clicks, domains, workspaces, members]: [i64; 5]| {
            serde_json::json!({ "price": price, "default": default, "values": {
                "conversions": paid, "mcp": paid, "api": paid, "routes": routes, "monthly_clicks": clicks,
                "custom_domains": domains, "workspaces": workspaces, "workspace_members": members,
            } })
        };
        assert_eq!(plan_values(&pool, "free").await, plan(None, true, false, [50, 10_000, 1, 1, 2]));
        assert_eq!(plan_values(&pool, "pro").await, plan(Some(900), false, true, [1_000, 100_000, 3, 3, 10]));
        assert_eq!(plan_values(&pool, "agency").await, plan(Some(4900), false, true, [10_000, 1_000_000, 50, 50, 50]));
    }

    #[tokio::test]
    #[ignore = "needs PostgreSQL"]
    async fn the_update_keeps_an_administrators_values_and_plans() {
        let pool = pool_before_agency().await;
        sqlx::query("UPDATE plan_entitlements SET value = '25' WHERE key = 'custom_domains' AND plan_id = (SELECT id FROM plans WHERE key = 'pro')")
            .execute(&pool).await.unwrap();
        let repo = PgPlanRepository::new(pool.clone());
        repo.create(&input("agency", false), &admin()).await.unwrap();
        let agency = plan_values(&pool, "agency").await;

        add_agency(&pool).await;
        let pro = plan_values(&pool, "pro").await;
        assert_eq!((&pro["values"]["custom_domains"], &pro["values"]["routes"]), (&serde_json::json!(25), &serde_json::json!(1000)));
        assert_eq!(plan_values(&pool, "agency").await, agency, "the administrator's plan is unchanged");
        assert_eq!(agency["values"].get("api"), None);
        assert_eq!(pro["values"]["api"], true, "a seeded plan with edited limits still gets the new feature");
    }

    #[tokio::test]
    #[ignore = "needs PostgreSQL"]
    async fn nothing_is_queued_when_pro_was_customised() {
        let pool = pool_before_agency().await;
        sqlx::query("UPDATE plan_entitlements SET value = '7' WHERE key <> 'conversions' AND key <> 'mcp' AND plan_id = (SELECT id FROM plans WHERE key = 'pro')")
            .execute(&pool).await.unwrap();
        let user = insert_pro_user(&pool).await;
        add_agency(&pool).await;
        assert_eq!(reconciles_queued(&pool, &user).await, 0);
    }

    #[tokio::test]
    #[ignore = "needs PostgreSQL"]
    async fn users_on_pro_get_the_new_limits() {
        use crate::application::services::{CoverageSignal, EntitlementService, PlanEnforcementService};
        use crate::domain::traits::MockWorkspaceRepository;
        use std::sync::Arc;

        let pool = pool_before_agency().await;
        let (pro, free) = (insert_pro_user(&pool).await, insert_user(&pool).await);
        let personal = owned_workspace(&pool, &pro, "System").await;
        let mut newest = Vec::new();
        for age in 0..1_003 {
            let id = insert_owned_route(&pool, personal, &pro, age, false).await;
            if age < 3 {
                newest.push(id);
            }
        }
        add_agency(&pool).await;
        assert_eq!((reconciles_queued(&pool, &pro).await, reconciles_queued(&pool, &free).await), (1, 0));

        // What the outbox does with the queued message.
        let payload: String = sqlx::query_scalar(
            "SELECT payload FROM outbox_messages WHERE message_type = 'ReconcileEntitlements' AND status = 'Pending'",
        )
        .fetch_one(&pool).await.unwrap();
        let expected = OutboxMessage::reconcile_entitlements(&pro);
        let payload: serde_json::Value = serde_json::from_str(&payload).unwrap();
        assert_eq!(payload, expected.payload);
        let repo = Arc::new(PgPlanRepository::new(pool.clone()));
        let entitlements = Arc::new(EntitlementService::new(repo.clone(), Arc::new(MockWorkspaceRepository::new())));
        let service = PlanEnforcementService::new(repo, entitlements, CoverageSignal::default());
        service.reconcile(payload["owner_id"].as_str().unwrap()).await.unwrap();

        let mut suspended: Vec<Uuid> =
            sqlx::query_scalar("SELECT id FROM routes WHERE suspended_by_plan").fetch_all(&pool).await.unwrap();
        suspended.sort();
        newest.sort();
        assert_eq!(suspended, newest, "only the newest routes above 1,000 are suspended");
    }
}
