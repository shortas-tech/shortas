//! Plan repository implementation using SQLx.

use std::collections::BTreeMap;

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sqlx::{postgres::PgRow, PgPool, Postgres, Row, Transaction};
use tracing::warn;
use uuid::Uuid;

use super::conversion_repo::queue_propagation;
use super::{audit_log, plan_limits, route_coverage};
use crate::domain::entities::{
    actions, Actor, ApiError, AuditEntry, AuditTarget, BillingInterval, EntitlementGrant, EntitlementKey, EntitlementValue, Entitlements,
    OutboxMessage, Plan, PlanPrice, ResourceUsage, Result,
};
use crate::domain::traits::{PlanInput, PlanRepository, SuspendableKind, SuspensionChanges, UserPlan};

/// Ranks an owner's resources of one kind by `plan_order`; rows past the
/// limit ($2, NULL for unlimited) are suspended, the rest restored. Only rows
/// whose flag changes are written. $1 is the owner.
const RECONCILE_DOMAINS: &str = "\
    WITH ranked AS ( \
        SELECT id, ROW_NUMBER() OVER (ORDER BY plan_order, id) AS n \
        FROM route_domains WHERE owner_id = $1 AND NOT is_shared) \
    UPDATE route_domains t SET suspended_by_plan = ($2::bigint IS NOT NULL AND r.n > $2) \
    FROM ranked r \
    WHERE t.id = r.id AND t.suspended_by_plan <> ($2::bigint IS NOT NULL AND r.n > $2) \
    RETURNING t.id";

const RECONCILE_WORKSPACES: &str = "\
    WITH ranked AS ( \
        SELECT w.id, ROW_NUMBER() OVER (ORDER BY w.plan_order, w.id) AS n \
        FROM workspaces w JOIN user_workspaces uw ON uw.workspace_id = w.id \
        WHERE uw.user_id = $1 AND uw.role = 'Owner' AND w.type <> 'System') \
    UPDATE workspaces t SET suspended_by_plan = ($2::bigint IS NOT NULL AND r.n > $2) \
    FROM ranked r \
    WHERE t.id = r.id AND t.suspended_by_plan <> ($2::bigint IS NOT NULL AND r.n > $2) \
    RETURNING t.id";

/// The owner's routes past the limit, by `plan_order`. Variants are not
/// ranked: they follow their main route when served.
fn reconcile_routes_sql() -> String {
    format!(
        "WITH ranked AS ( \
            SELECT id, ROW_NUMBER() OVER (ORDER BY plan_order, id) AS n FROM ({owned}) owned) \
         UPDATE routes t SET suspended_by_plan = ($2::bigint IS NOT NULL AND r.n > $2) \
         FROM ranked r \
         WHERE t.id = r.id AND t.suspended_by_plan <> ($2::bigint IS NOT NULL AND r.n > $2) \
         RETURNING t.id",
        owned = plan_limits::OWNED_ROUTES
    )
}

/// Per workspace the owner owns, personal one included.
const RECONCILE_MEMBERSHIPS: &str = "\
    WITH owned AS ( \
        SELECT workspace_id FROM user_workspaces WHERE user_id = $1 AND role = 'Owner'), \
    ranked AS ( \
        SELECT m.id, ROW_NUMBER() OVER (PARTITION BY m.workspace_id ORDER BY m.plan_order, m.id) AS n \
        FROM user_workspaces m JOIN owned o ON o.workspace_id = m.workspace_id \
        WHERE m.role <> 'Owner') \
    UPDATE user_workspaces t SET suspended_by_plan = ($2::bigint IS NOT NULL AND r.n > $2) \
    FROM ranked r \
    WHERE t.id = r.id AND t.suspended_by_plan <> ($2::bigint IS NOT NULL AND r.n > $2) \
    RETURNING t.id";

fn db_err(e: sqlx::Error) -> ApiError {
    ApiError::internal(e.to_string())
}

fn is_violation(e: &sqlx::Error, code: &str) -> bool {
    matches!(e, sqlx::Error::Database(d) if d.code().as_deref() == Some(code))
}

const UNIQUE_VIOLATION: &str = "23505";
const FOREIGN_KEY_VIOLATION: &str = "23503";

/// A plan as an admin submitted it, for the audit log.
fn input_json(input: &PlanInput) -> serde_json::Value {
    let entitlements: serde_json::Map<String, serde_json::Value> =
        input.entitlements.iter().map(|(k, v)| (k.as_str().to_string(), v.to_json())).collect();
    serde_json::json!({
        "key": input.key,
        "name": input.name,
        "price": input.price.as_ref().map(|p| serde_json::json!({
            "amountCents": p.amount_cents,
            "currency": p.currency,
            "interval": p.interval.as_str(),
        })),
        "isDefault": input.is_default,
        "entitlements": entitlements,
    })
}

fn plan_json(plan: &Option<Plan>) -> Option<serde_json::Value> {
    plan.as_ref().and_then(|p| serde_json::to_value(p).ok())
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

    async fn values_of(&self, plan_ids: &[Uuid]) -> Result<BTreeMap<Uuid, BTreeMap<EntitlementKey, EntitlementValue>>> {
        let rows = sqlx::query("SELECT plan_id, key, value FROM plan_entitlements WHERE plan_id = ANY($1)")
            .bind(plan_ids)
            .fetch_all(&self.pool)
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

    async fn plans_where(&self, filter: &str, id: Option<Uuid>) -> Result<Vec<Plan>> {
        let sql = format!("SELECT * FROM plans {filter} ORDER BY price_cents NULLS FIRST, created_at");
        let rows = sqlx::query(&sql).bind(id).fetch_all(&self.pool).await.map_err(db_err)?;
        let ids: Vec<Uuid> = rows.iter().map(|r| r.try_get("id")).collect::<std::result::Result<_, _>>().map_err(db_err)?;
        let mut values = self.values_of(&ids).await?;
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

    async fn write_plan(&self, id: Uuid, input: &PlanInput, create: bool, actor: &Actor) -> Result<Plan> {
        let before = if create { None } else { plan_json(&self.get(id).await?) };
        let mut tx = self.pool.begin().await.map_err(db_err)?;

        if !create {
            let was_default: Option<bool> = sqlx::query_scalar("SELECT is_default FROM plans WHERE id = $1 FOR UPDATE")
                .bind(id)
                .fetch_optional(&mut *tx)
                .await
                .map_err(db_err)?;
            match was_default {
                None => return Err(ApiError::not_found("Plan", &id.to_string())),
                Some(true) if !input.is_default => {
                    return Err(ApiError::validation(
                        "The default plan stays the default until another plan is made the default",
                    ))
                }
                _ => {}
            }
        }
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
        let sql = if create {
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
        if !create {
            queue_reconcile_for_plan(&mut tx, id).await?;
        }
        let action = if create { actions::PLAN_CREATE } else { actions::PLAN_UPDATE };
        let entry = AuditEntry::new(actor, action, AuditTarget::Plan, id.to_string(), before, Some(input_json(input)));
        audit_log::record(&mut tx, &entry).await?;
        tx.commit().await.map_err(db_err)?;

        self.get(id).await?.ok_or_else(|| ApiError::internal("Plan vanished after save"))
    }

    async fn usage(&self, sql: &str, bind: impl Into<UsageBind>) -> Result<ResourceUsage> {
        let query = sqlx::query_as::<_, (i64, i64)>(sql);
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
        self.write_plan(Uuid::new_v4(), input, true, actor).await
    }

    async fn update(&self, id: Uuid, input: &PlanInput, actor: &Actor) -> Result<Plan> {
        self.write_plan(id, input, false, actor).await
    }

    async fn delete(&self, id: Uuid, actor: &Actor) -> Result<()> {
        let before = plan_json(&self.get(id).await?);
        let mut tx = self.pool.begin().await.map_err(db_err)?;
        let is_default: Option<bool> = sqlx::query_scalar("SELECT is_default FROM plans WHERE id = $1 FOR UPDATE")
            .bind(id)
            .fetch_optional(&mut *tx)
            .await
            .map_err(db_err)?;
        match is_default {
            None => return Err(ApiError::not_found("Plan", &id.to_string())),
            Some(true) => return Err(ApiError::conflict("The default plan cannot be deleted")),
            Some(false) => {}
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
        let entry = AuditEntry::new(actor, actions::PLAN_DELETE, AuditTarget::Plan, id.to_string(), before, None);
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
            Some(serde_json::json!({ "planId": before })),
            Some(serde_json::json!({ "planId": plan_id })),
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
        self.usage(&plan_limits::route_usage_sql(), owner_id).await
    }

    async fn apply_suspensions(&self, owner_id: &str, entitlements: &Entitlements) -> Result<SuspensionChanges> {
        let limit = |key: EntitlementKey| entitlements.limit(key).map(|l| l.min(i64::MAX as u64) as i64);
        let mut tx = self.pool.begin().await.map_err(db_err)?;
        plan_limits::lock(&mut tx, &plan_limits::owner_lock(owner_id)).await?;

        let mut changes = SuspensionChanges::default();
        for (sql, key, out) in [
            (RECONCILE_DOMAINS, EntitlementKey::CustomDomains, &mut changes.domains),
            (RECONCILE_WORKSPACES, EntitlementKey::Workspaces, &mut changes.workspaces),
            (RECONCILE_MEMBERSHIPS, EntitlementKey::WorkspaceMembers, &mut changes.memberships),
        ] {
            *out = sqlx::query_scalar(sql)
                .bind(owner_id)
                .bind(limit(key))
                .fetch_all(&mut *tx)
                .await
                .map_err(db_err)?;
        }
        for domain in &changes.domains {
            queue_message(&mut tx, &OutboxMessage::sync_domain_routes(*domain)).await?;
        }
        changes.routes = sqlx::query_scalar(&reconcile_routes_sql())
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
            owned = plan_limits::OWNED_ROUTES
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
        let rows: Vec<(Uuid, bool, DateTime<Utc>, Option<Uuid>)> = sqlx::query_as(select)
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
        sqlx::query(&sql)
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
        assert_eq!(summary[3].2, Some(serde_json::json!({ "planId": plan.id })));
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

        let err = repo.update(plan.id, &input(&key, false), &admin()).await.unwrap_err();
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
        let default = repo.list().await.unwrap().into_iter().find(|p| p.is_default).unwrap();
        assert_eq!(repo.delete(default.id, &admin()).await.unwrap_err().code, ErrorCode::Conflict);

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
        repo.update(plan.id, &changed, &admin()).await.unwrap();
        assert_eq!(reconciles_queued(&pool, &user).await, 5, "plan edits fan out to its users");

        assert_eq!(repo.set_user_plan("nobody", plan.id, &admin()).await.unwrap_err().code, ErrorCode::NotFound);
        assert_eq!(repo.set_user_plan(&user, Uuid::new_v4(), &admin()).await.unwrap_err().code, ErrorCode::NotFound);
        assert!(repo.user_plan("nobody").await.unwrap().is_none());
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
    async fn insert_owned_route(pool: &PgPool, workspace: Option<Uuid>, owner: &str, age_days: i32, variant: bool) -> Uuid {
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
                .bind(Uuid::new_v4()).bind(row).bind(workspace.map(|w| w.to_string())).bind(owner)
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

        insert_owned_route(&pool, Some(personal), &owner, 3, true).await;
        let suspended = insert_owned_route(&pool, Some(team), &owner, 2, false).await;
        sqlx::query("UPDATE routes SET suspended_by_plan = TRUE WHERE id = $1").bind(suspended).execute(&pool).await.unwrap();
        insert_owned_route(&pool, None, &owner, 1, false).await;
        insert_owned_route(&pool, Some(elsewhere), &other, 1, false).await;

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
            ids.push(insert_owned_route(&pool, Some(ws), &owner, 20 - i, i == 0).await);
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
            insert_owned_route(&pool, Some(team), &owner, 3, false).await,
            insert_owned_route(&pool, Some(team), &owner, 2, false).await,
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
}
