//! What safety checks found on routes, and administrators' decisions on it.
//! Every write happens with the route's row locked.

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sqlx::postgres::PgRow;
use sqlx::types::Json;
use sqlx::{PgPool, Postgres, Row, Transaction};
use uuid::Uuid;

use super::plan_repo::queue_message;
use crate::domain::entities::{
    covers, Actor, ApiError, Findings, OutboxMessage, Result, Route, RouteProperties, RouteSafety, SafetyCheck,
    SafetyDecision, SafetyVerdict,
};
use crate::domain::traits::RouteSafetyRepository;

pub struct PgRouteSafetyRepository {
    pool: PgPool,
}

impl PgRouteSafetyRepository {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

fn db_err(e: sqlx::Error) -> ApiError {
    ApiError::internal(e.to_string())
}

/// `route_safety` columns as `RouteSafety`. `decided_by_email` is looked up
/// by the admin queries only.
pub(super) fn safety_row(row: &PgRow) -> Result<RouteSafety> {
    let decision: Option<String> = row.try_get("decision").map_err(db_err)?;
    Ok(RouteSafety {
        findings: row.try_get::<Json<Findings>, _>("findings").map_err(db_err)?.0,
        flagged_since: row.try_get("flagged_since").map_err(db_err)?,
        last_checked_at: row.try_get("last_checked_at").map_err(db_err)?,
        cleared_at: row.try_get("cleared_at").map_err(db_err)?,
        waiting_since: row.try_get("waiting_since").map_err(db_err)?,
        decision: decision.as_deref().and_then(SafetyDecision::parse),
        decided_findings: row.try_get::<Json<Findings>, _>("decided_findings").map_err(db_err)?.0,
        decided_by: row.try_get("decided_by").map_err(db_err)?,
        decided_by_email: None,
        decided_at: row.try_get("decided_at").map_err(db_err)?,
        decision_reason: row.try_get("decision_reason").map_err(db_err)?,
    })
}

/// The stored evidence and decision; `None` if nothing was ever flagged.
pub(super) async fn load(tx: &mut Transaction<'_, Postgres>, route_id: Uuid) -> Result<Option<RouteSafety>> {
    sqlx::query("SELECT * FROM route_safety WHERE route_id = $1")
        .bind(route_id)
        .fetch_optional(&mut **tx)
        .await
        .map_err(db_err)?
        .as_ref()
        .map(safety_row)
        .transpose()
}

/// Store a decision on `findings` and take the route off the queue. Without
/// a decision, or with nothing to approve, any earlier one ends.
pub(super) async fn decide(
    tx: &mut Transaction<'_, Postgres>,
    route_id: Uuid,
    decision: Option<(SafetyDecision, &Findings)>,
    by: &Actor,
) -> Result<()> {
    let empty = Findings::new();
    let (decision, findings) = match decision {
        Some((SafetyDecision::Allowed, findings)) if findings.is_empty() => (None, &empty),
        Some((decision, findings)) => (Some(decision), findings),
        None => (None, &empty),
    };
    sqlx::query(
        "INSERT INTO route_safety (route_id, decision, decided_findings, decided_by, decided_at, decision_reason) \
         VALUES ($1, $2, $3, CASE WHEN $2::text IS NOT NULL THEN $4 END, \
                 CASE WHEN $2::text IS NOT NULL THEN NOW() END, CASE WHEN $2::text IS NOT NULL THEN $5 END) \
         ON CONFLICT (route_id) DO UPDATE SET decision = EXCLUDED.decision, waiting_since = NULL, \
             decided_findings = EXCLUDED.decided_findings, decided_by = EXCLUDED.decided_by, \
             decided_at = EXCLUDED.decided_at, decision_reason = EXCLUDED.decision_reason",
    )
    .bind(route_id)
    .bind(decision.map(SafetyDecision::as_str))
    .bind(Json(findings))
    .bind(&by.id)
    .bind(&by.reason)
    .execute(&mut **tx)
    .await
    .map_err(db_err)?;
    Ok(())
}

/// Move a route between the active and blocked counts of its workspace, which
/// follow the stored status of main routes.
pub(super) async fn count_status_change(
    tx: &mut Transaction<'_, Postgres>,
    workspace_id: Uuid,
    blocked: bool,
) -> Result<()> {
    let delta: i64 = if blocked { 1 } else { -1 };
    sqlx::query(
        "UPDATE workspace_stats \
         SET active_route_count = GREATEST(active_route_count - $2, 0), \
             blocked_route_count = GREATEST(blocked_route_count + $2, 0), updated_at = NOW() \
         WHERE workspace_id = $1",
    )
    .bind(workspace_id)
    .bind(delta)
    .execute(&mut **tx)
    .await
    .map_err(db_err)?;
    Ok(())
}

/// The parts of a route a check result depends on.
struct Checked {
    main: bool,
    blocked: bool,
    reason: Option<String>,
    workspace_id: Option<Uuid>,
    route: Route,
}

impl Checked {
    async fn lock(tx: &mut Transaction<'_, Postgres>, route_id: Uuid) -> Result<Option<Self>> {
        let Some(row) = sqlx::query(
            "SELECT r.switch, r.link, r.dest, r.policy_json, r.status, r.status_reason, p.workspace_id \
             FROM routes r LEFT JOIN route_properties p ON p.route_id = r.id WHERE r.id = $1 FOR UPDATE OF r",
        )
        .bind(route_id)
        .fetch_optional(&mut **tx)
        .await
        .map_err(db_err)?
        else {
            return Ok(None);
        };
        let switch: String = row.try_get("switch").map_err(db_err)?;
        let policy: String = row.try_get("policy_json").map_err(db_err)?;
        let status: String = row.try_get("status").map_err(db_err)?;
        let workspace: Option<String> = row.try_get("workspace_id").map_err(db_err)?;
        let mut route = Route::new(
            switch.clone(),
            row.try_get("link").map_err(db_err)?,
            row.try_get("dest").map_err(db_err)?,
            RouteProperties::default(),
        );
        route.policy = serde_json::from_str(&policy).unwrap_or_default();
        Ok(Some(Self {
            main: switch == "main",
            blocked: status != "Active",
            reason: row.try_get("status_reason").map_err(db_err)?,
            workspace_id: workspace.and_then(|w| Uuid::parse_str(&w).ok()),
            route,
        }))
    }
}

#[async_trait]
impl RouteSafetyRepository for PgRouteSafetyRepository {
    async fn apply(&self, route_id: Uuid, check: &SafetyCheck) -> Result<()> {
        let mut tx = self.pool.begin().await.map_err(db_err)?;
        let Some(current) = Checked::lock(&mut tx, route_id).await? else {
            return Ok(());
        };
        match &check.verdict {
            SafetyVerdict::Safe => record_pass(&mut tx, route_id, current.blocked, check.checked_at).await?,
            SafetyVerdict::Unsafe { reason, findings, complete } => {
                let mut findings = findings.clone();
                if *complete {
                    let destinations = current.route.web_destinations();
                    findings.retain(|f| destinations.contains(f.url.as_str()));
                    if findings.is_empty() {
                        // The destinations changed since: a new check is due.
                        return Ok(());
                    }
                }
                let stored = load(&mut tx, route_id).await?;
                let settled = stored.as_ref().is_some_and(|s| match s.decision {
                    Some(SafetyDecision::Allowed) => covers(&s.decided_findings, &findings),
                    Some(SafetyDecision::Kept) => current.blocked && covers(&s.decided_findings, &findings),
                    None => false,
                });
                record_findings(&mut tx, route_id, &findings, check.checked_at, settled).await?;
                if !settled && (!current.blocked || current.reason.as_deref() != Some(reason)) {
                    sqlx::query(
                        "UPDATE routes SET status = 'Blocked', status_reason = $2, updated_at = NOW() WHERE id = $1",
                    )
                    .bind(route_id)
                    .bind(reason)
                    .execute(&mut *tx)
                    .await
                    .map_err(db_err)?;
                    if let (true, false, Some(workspace)) = (current.main, current.blocked, current.workspace_id) {
                        count_status_change(&mut tx, workspace, true).await?;
                    }
                    queue_message(&mut tx, &OutboxMessage::sync_route(route_id)).await?;
                }
            }
        }
        tx.commit().await.map_err(db_err)
    }
}

/// A blocked route that has just become safe waits for a decision again.
async fn record_pass(
    tx: &mut Transaction<'_, Postgres>,
    route_id: Uuid,
    blocked: bool,
    at: DateTime<Utc>,
) -> Result<()> {
    if blocked {
        // A block from before findings were kept may have no row yet.
        sqlx::query("INSERT INTO route_safety (route_id) VALUES ($1) ON CONFLICT DO NOTHING")
            .bind(route_id)
            .execute(&mut **tx)
            .await
            .map_err(db_err)?;
    }
    sqlx::query(
        "UPDATE route_safety SET last_checked_at = $2, cleared_at = COALESCE(cleared_at, $2), \
             waiting_since = CASE WHEN $3 AND cleared_at IS NULL THEN COALESCE(waiting_since, NOW()) \
                                  ELSE waiting_since END \
         WHERE route_id = $1",
    )
    .bind(route_id)
    .bind(at)
    .bind(blocked)
    .execute(&mut **tx)
    .await
    .map_err(db_err)?;
    Ok(())
}

/// Findings a decision settles leave the queue; others end the decision and
/// wait, keeping their place if they already do.
async fn record_findings(
    tx: &mut Transaction<'_, Postgres>,
    route_id: Uuid,
    findings: &Findings,
    at: DateTime<Utc>,
    settled: bool,
) -> Result<()> {
    sqlx::query(
        "INSERT INTO route_safety AS s (route_id, findings, flagged_since, last_checked_at, waiting_since) \
         VALUES ($1, $2, $3, $3, NOW()) \
         ON CONFLICT (route_id) DO UPDATE SET findings = EXCLUDED.findings, \
             flagged_since = CASE WHEN s.cleared_at IS NULL THEN COALESCE(s.flagged_since, $3) ELSE $3 END, \
             last_checked_at = $3, cleared_at = NULL, \
             waiting_since = CASE WHEN $4 THEN NULL ELSE COALESCE(s.waiting_since, NOW()) END, \
             decision = CASE WHEN $4 THEN s.decision END, \
             decided_findings = CASE WHEN $4 THEN s.decided_findings ELSE '[]' END, \
             decided_by = CASE WHEN $4 THEN s.decided_by END, \
             decided_at = CASE WHEN $4 THEN s.decided_at END, \
             decision_reason = CASE WHEN $4 THEN s.decision_reason END",
    )
    .bind(route_id)
    .bind(Json(findings))
    .bind(at)
    .bind(settled)
    .execute(&mut **tx)
    .await
    .map_err(db_err)?;
    Ok(())
}
