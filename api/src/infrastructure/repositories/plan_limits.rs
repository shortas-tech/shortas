//! Limit checks that run inside a create's own transaction, under an
//! advisory lock, so concurrent creates cannot both pass.

use sqlx::{AssertSqlSafe, Postgres, Transaction};

use crate::domain::entities::{ApiError, EntitlementKey, EntitlementValue, Result};

fn db_err(e: sqlx::Error) -> ApiError {
    ApiError::internal(e.to_string())
}

/// Serializes plan-limited writes (and reconciles) for one owner.
pub(crate) fn owner_lock(owner_id: &str) -> String {
    format!("plan-owner:{owner_id}")
}

/// Serializes membership writes for one workspace.
pub(crate) fn members_lock(workspace_id: uuid::Uuid) -> String {
    format!("plan-members:{workspace_id}")
}

/// The routes of every owner in `owners`, a relation with an `owner_id`:
/// `main` rows (variants do not count) in workspaces they own, plus any route
/// without a workspace that is theirs directly. Selects `columns` of the
/// owner `o`, and the route's `id`, `plan_order` and `suspended_by_plan`.
pub(crate) fn owned_routes(owners: &str, columns: &str) -> String {
    format!(
        "SELECT {columns}, r.id, r.plan_order, r.suspended_by_plan \
         FROM {owners} o \
         JOIN user_workspaces ow ON ow.user_id = o.owner_id AND ow.role = 'Owner' \
         JOIN route_properties p ON LOWER(p.workspace_id) = ow.workspace_id::text \
         JOIN routes r ON r.id = p.route_id AND r.switch = 'main' \
         UNION ALL \
         SELECT {columns}, r.id, r.plan_order, r.suspended_by_plan \
         FROM {owners} o \
         JOIN route_properties p ON p.owner_id = o.owner_id AND p.workspace_id IS NULL \
         JOIN routes r ON r.id = p.route_id AND r.switch = 'main'"
    )
}

/// The routes of the owner bound as `$1`.
pub(crate) fn owned_routes_of_one() -> String {
    owned_routes("(SELECT $1::text AS owner_id)", "o.owner_id")
}

/// How many routes count toward the owner's `routes` limit, and how many of
/// those are plan-suspended.
pub(crate) fn route_usage_sql() -> String {
    format!("SELECT COUNT(*), COUNT(*) FILTER (WHERE suspended_by_plan) FROM ({}) owned", owned_routes_of_one())
}

/// Locks the owner and refuses unless `adding` more routes fit.
pub(crate) async fn guard_routes(
    tx: &mut Transaction<'_, Postgres>,
    owner_id: &str,
    limit: Option<u64>,
    adding: u64,
) -> Result<()> {
    lock(tx, &owner_lock(owner_id)).await?;
    if limit.is_none() || adding == 0 {
        return Ok(());
    }
    let (used, _): (i64, i64) = sqlx::query_as(AssertSqlSafe(route_usage_sql()))
        .bind(owner_id)
        .fetch_one(&mut **tx)
        .await
        .map_err(db_err)?;
    check_room(EntitlementKey::Routes, limit, used, adding)
}

/// Members other than the Owner plus live pending invitations, leaving out
/// the invitation being accepted (it becomes the new membership).
pub(crate) async fn member_count(
    tx: &mut Transaction<'_, Postgres>,
    workspace_id: uuid::Uuid,
    accepting: Option<uuid::Uuid>,
) -> Result<i64> {
    sqlx::query_scalar(
        "SELECT \
            (SELECT COUNT(*) FROM user_workspaces WHERE workspace_id = $1 AND role <> 'Owner') + \
            (SELECT COUNT(*) FROM workspace_invitations \
              WHERE workspace_id = $1 AND status = 'Pending' AND expires_at > NOW() \
                AND id IS DISTINCT FROM $2)",
    )
    .bind(workspace_id)
    .bind(accepting)
    .fetch_one(&mut **tx)
    .await
    .map_err(db_err)
}

/// Locks the workspace's memberships and refuses when no room is left.
pub(crate) async fn guard_members(
    tx: &mut Transaction<'_, Postgres>,
    workspace_id: uuid::Uuid,
    limit: Option<u64>,
    accepting: Option<uuid::Uuid>,
) -> Result<()> {
    lock(tx, &members_lock(workspace_id)).await?;
    let used = member_count(tx, workspace_id, accepting).await?;
    check(EntitlementKey::WorkspaceMembers, limit, used)
}

/// Held until the transaction ends.
pub(crate) async fn lock(tx: &mut Transaction<'_, Postgres>, key: &str) -> Result<()> {
    sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended($1, 0))")
        .bind(key)
        .execute(&mut **tx)
        .await
        .map_err(db_err)?;
    Ok(())
}

/// Refuses with upgrade required unless one more fits beside `used`.
pub(crate) fn check(key: EntitlementKey, limit: Option<u64>, used: i64) -> Result<()> {
    check_room(key, limit, used, 1)
}

/// Refuses with upgrade required unless `adding` more fit beside `used`.
pub(crate) fn check_room(key: EntitlementKey, limit: Option<u64>, used: i64, adding: u64) -> Result<()> {
    let used = used.max(0) as u64;
    match limit {
        Some(limit) if used.saturating_add(adding) > limit => Err(ApiError::upgrade_required(
            key.as_str(),
            EntitlementValue::Limit(Some(limit)).to_json(),
            Some(used),
        )),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::entities::ErrorCode;

    #[test]
    fn check_allows_until_the_limit() {
        assert!(check(EntitlementKey::CustomDomains, Some(2), 1).is_ok());
        assert!(check(EntitlementKey::CustomDomains, None, 1_000).is_ok());
        let err = check(EntitlementKey::CustomDomains, Some(2), 2).unwrap_err();
        assert_eq!(err.code, ErrorCode::UpgradeRequired);
        assert_eq!(err.entitlement.unwrap().usage, Some(2));
    }

    #[test]
    fn check_room_counts_the_whole_batch() {
        assert!(check_room(EntitlementKey::Routes, Some(50), 45, 5).is_ok());
        let err = check_room(EntitlementKey::Routes, Some(50), 45, 10).unwrap_err();
        assert_eq!(err.entitlement.as_ref().unwrap().key, "routes");
        assert_eq!(err.entitlement.unwrap().usage, Some(45));
        assert!(check_room(EntitlementKey::Routes, None, 45, 10_000).is_ok());
    }
}
