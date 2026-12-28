//! Cross-tenant reads for the admin panel. Kept apart from the
//! tenant-scoped repositories so no tenant query can lose its workspace
//! filter by sharing code with these.

use sqlx::postgres::PgRow;
use sqlx::{AssertSqlSafe, PgPool, Row};
use uuid::Uuid;

use super::plan_repo::parse_value;
use super::route_safety_repo::safety_row;
use crate::domain::entities::{ApiError, Result, RouteSafety, SafetyDecision};
use crate::domain::traits::{
    AdminGrant, AdminRoute, AdminUser, AdminUserDetail, Cursor, DomainFilter, EffectiveStatus, Overview, OwnedWorkspace, Page, PlanUsers,
    RouteCounts, RouteFiltersAdmin, UserFilters,
};

pub(super) fn db_err(e: sqlx::Error) -> ApiError {
    ApiError::internal(e.to_string())
}

/// Every main route with its Owner and effective status, as `admin_routes`.
///
/// The status uses the precedence of `served()` in the route service: an
/// admin block on the route or its Owner, then a plan suspension of the route
/// or its domain, then the stored status (a safety block). Keep the two in
/// step.
///
/// Lists of these are not kept as prepared statements: after five uses
/// PostgreSQL may plan one for any filters at once, which takes minutes with
/// many routes, instead of for the filters given.
const ADMIN_ROUTES: &str = "\
WITH base AS ( \
    SELECT r.id, r.link, r.dest, r.domain_id, r.status, r.status_reason, r.created_at, \
           r.admin_blocked_at, r.admin_block_reason, r.admin_blocked_by, \
           (SELECT au.email FROM users au WHERE au.id = r.admin_blocked_by) AS admin_blocked_by_email, \
           r.suspended_by_plan OR COALESCE(d.suspended_by_plan, FALSE) AS plan_suspended, \
           d.name AS domain_name, p.workspace_id, w.name AS workspace_name, \
           s.route_id IS NOT NULL AS has_safety, s.findings, s.flagged_since, s.last_checked_at, s.cleared_at, \
           s.waiting_since, s.decision, s.decided_findings, s.decided_by, s.decided_at, s.decision_reason, \
           (SELECT au.email FROM users au WHERE au.id = s.decided_by) AS decided_by_email, \
           COALESCE( \
               (SELECT uw.user_id FROM user_workspaces uw \
                WHERE uw.workspace_id::text = LOWER(p.workspace_id) AND uw.role = 'Owner' LIMIT 1), \
               p.owner_id) AS owner_id \
    FROM routes r \
    JOIN route_properties p ON p.route_id = r.id \
    LEFT JOIN route_domains d ON d.id = r.domain_id \
    LEFT JOIN workspaces w ON w.id::text = LOWER(p.workspace_id) \
    LEFT JOIN route_safety s ON s.route_id = r.id \
    WHERE r.switch = 'main' \
), admin_routes AS ( \
    SELECT b.*, ou.email AS owner_email, ou.blocked_at IS NOT NULL AS owner_blocked, \
           CASE \
               WHEN b.admin_blocked_at IS NOT NULL OR ou.blocked_at IS NOT NULL THEN 'admin' \
               WHEN b.plan_suspended THEN 'plan' \
               WHEN b.status <> 'Active' THEN 'safety' \
               ELSE 'active' \
           END AS effective \
    FROM base b LEFT JOIN users ou ON ou.id = b.owner_id \
) ";

fn route_row(row: &PgRow) -> Result<AdminRoute> {
    let effective: String = row.try_get("effective").map_err(db_err)?;
    let status = EffectiveStatus::parse(&effective).ok_or_else(|| ApiError::internal("Unknown route status"))?;
    let stored: String = row.try_get("status").map_err(db_err)?;
    let safety = if row.try_get("has_safety").map_err(db_err)? {
        let email = row.try_get("decided_by_email").map_err(db_err)?;
        let safety = RouteSafety { decided_by_email: email, ..safety_row(row)? };
        (stored != "Active" || safety.decision == Some(SafetyDecision::Allowed)).then_some(safety)
    } else {
        None
    };
    Ok(AdminRoute {
        id: row.try_get("id").map_err(db_err)?,
        link: row.try_get("link").map_err(db_err)?,
        dest: row.try_get("dest").map_err(db_err)?,
        domain_id: row.try_get("domain_id").map_err(db_err)?,
        domain: row.try_get("domain_name").map_err(db_err)?,
        status,
        safety_blocked: stored != "Active",
        safety,
        plan_suspended: row.try_get("plan_suspended").map_err(db_err)?,
        threat: if stored == "Active" { None } else { row.try_get("status_reason").map_err(db_err)? },
        admin_blocked_at: row.try_get("admin_blocked_at").map_err(db_err)?,
        admin_block_reason: row.try_get("admin_block_reason").map_err(db_err)?,
        admin_blocked_by: row.try_get("admin_blocked_by").map_err(db_err)?,
        admin_blocked_by_email: row.try_get("admin_blocked_by_email").map_err(db_err)?,
        owner_blocked: row.try_get("owner_blocked").map_err(db_err)?,
        workspace_id: row.try_get("workspace_id").map_err(db_err)?,
        workspace: row.try_get("workspace_name").map_err(db_err)?,
        owner_id: row.try_get("owner_id").map_err(db_err)?,
        owner_email: row.try_get("owner_email").map_err(db_err)?,
        created_at: row.try_get("created_at").map_err(db_err)?,
    })
}

pub(crate) async fn overview(pool: &PgPool) -> Result<Overview> {
    let users = sqlx::query("SELECT COUNT(*) AS total, COUNT(*) FILTER (WHERE blocked_at IS NOT NULL) AS blocked FROM users")
        .fetch_one(pool)
        .await
        .map_err(db_err)?;
    let users_by_plan = sqlx::query(
        "SELECT p.id, p.key, p.name, COUNT(u.id) AS users \
         FROM plans p LEFT JOIN users u ON u.plan_id = p.id \
         GROUP BY p.id, p.key, p.name ORDER BY users DESC, p.key",
    )
    .fetch_all(pool)
    .await
    .map_err(db_err)?
    .iter()
    .map(|r| {
        Ok(PlanUsers {
            plan_id: r.try_get("id").map_err(db_err)?,
            key: r.try_get("key").map_err(db_err)?,
            name: r.try_get("name").map_err(db_err)?,
            users: r.try_get("users").map_err(db_err)?,
        })
    })
    .collect::<Result<Vec<_>>>()?;
    let workspaces: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM workspaces").fetch_one(pool).await.map_err(db_err)?;
    let domains: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM route_domains").fetch_one(pool).await.map_err(db_err)?;

    let waiting_for_review: i64 =
        sqlx::query_scalar(AssertSqlSafe(format!("{ADMIN_ROUTES} SELECT COUNT(*) FROM admin_routes WHERE {WAITING}")))
            .fetch_one(pool)
            .await
            .map_err(db_err)?;
    let mut routes = RouteCounts::default();
    let rows = sqlx::query(AssertSqlSafe(format!("{ADMIN_ROUTES} SELECT effective, COUNT(*) AS n FROM admin_routes GROUP BY effective")))
        .fetch_all(pool)
        .await
        .map_err(db_err)?;
    for row in rows {
        let n: i64 = row.try_get("n").map_err(db_err)?;
        let effective: String = row.try_get("effective").map_err(db_err)?;
        match EffectiveStatus::parse(&effective) {
            Some(EffectiveStatus::Active) => routes.active = n,
            Some(EffectiveStatus::Safety) => routes.safety = n,
            Some(EffectiveStatus::Admin) => routes.admin = n,
            Some(EffectiveStatus::Plan) => routes.plan = n,
            None => {}
        }
        routes.total += n;
    }

    Ok(Overview {
        users: users.try_get("total").map_err(db_err)?,
        blocked_users: users.try_get("blocked").map_err(db_err)?,
        users_by_plan,
        workspaces,
        domains,
        routes,
        waiting_for_review,
        generated_at: chrono::Utc::now(),
    })
}

/// Users with their plan, block and what they own, as `u.*` plus columns.
const ADMIN_USERS: &str = "\
SELECT u.id, u.email, u.name, u.created_at, u.is_admin, u.blocked_at, u.blocked_reason, u.blocked_by, \
       (SELECT bu.email FROM users bu WHERE bu.id = u.blocked_by) AS blocked_by_email, \
       u.plan_id, pl.key AS plan_key, pl.name AS plan_name, \
       (SELECT COALESCE(jsonb_agg(jsonb_build_object('key', g.key, 'value', g.value) ORDER BY g.key), '[]'::jsonb) \
        FROM user_entitlement_grants g WHERE g.user_id = u.id) AS grants, \
       (SELECT COUNT(*) FROM user_workspaces uw WHERE uw.user_id = u.id AND uw.role = 'Owner') AS owned_workspaces, \
       (SELECT COUNT(*) FROM routes r JOIN route_properties p ON p.route_id = r.id \
        WHERE r.switch = 'main' AND ( \
            LOWER(p.workspace_id) IN (SELECT workspace_id::text FROM user_workspaces WHERE user_id = u.id AND role = 'Owner') \
            OR (p.workspace_id IS NULL AND p.owner_id = u.id))) AS routes \
FROM users u JOIN plans pl ON pl.id = u.plan_id ";

/// Stored grants, without keys the code no longer knows.
fn known_grants(stored: &serde_json::Value) -> Vec<AdminGrant> {
    stored
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|g| parse_value(g["key"].as_str()?, &g["value"]))
        .map(|(key, value)| AdminGrant { key: key.as_str().to_string(), value: value.to_json() })
        .collect()
}

fn user_row(row: &PgRow) -> Result<AdminUser> {
    Ok(AdminUser {
        id: row.try_get("id").map_err(db_err)?,
        email: row.try_get("email").map_err(db_err)?,
        name: row.try_get("name").map_err(db_err)?,
        plan_id: row.try_get("plan_id").map_err(db_err)?,
        plan_key: row.try_get("plan_key").map_err(db_err)?,
        plan_name: row.try_get("plan_name").map_err(db_err)?,
        grants: known_grants(&row.try_get("grants").map_err(db_err)?),
        created_at: row.try_get("created_at").map_err(db_err)?,
        is_admin: row.try_get("is_admin").map_err(db_err)?,
        blocked_at: row.try_get("blocked_at").map_err(db_err)?,
        blocked_reason: row.try_get("blocked_reason").map_err(db_err)?,
        blocked_by: row.try_get("blocked_by").map_err(db_err)?,
        blocked_by_email: row.try_get("blocked_by_email").map_err(db_err)?,
        owned_workspaces: row.try_get("owned_workspaces").map_err(db_err)?,
        routes: row.try_get("routes").map_err(db_err)?,
    })
}

/// `%q%` for `ILIKE`, with the pattern characters in `q` taken literally.
pub(super) fn contains(q: &Option<String>) -> Option<String> {
    q.as_ref().map(|q| format!("%{}%", q.replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_")))
}

/// The part of a search that can match a short URL: no scheme, query,
/// fragment or trailing slash. `None` if nothing is left.
fn short_url_text(q: &str) -> Option<String> {
    let q = q.trim();
    let q = q.split_once("://").map_or(q, |(_, rest)| rest);
    let q = q.split(['?', '#']).next().unwrap_or_default().trim_end_matches('/');
    (!q.is_empty()).then(|| q.to_string())
}

pub(crate) async fn users(pool: &PgPool, filters: &UserFilters) -> Result<Page<AdminUser>> {
    let limit = filters.limit.clamp(1, 200);
    let rows = sqlx::query(AssertSqlSafe(format!(
        "{ADMIN_USERS} \
         WHERE ($1::text IS NULL OR u.email ILIKE $1 OR u.name ILIKE $1) \
           AND ($2::uuid IS NULL OR u.plan_id = $2) \
           AND ($3::bool IS NULL OR (u.blocked_at IS NOT NULL) = $3) \
           AND ($4::timestamptz IS NULL OR (u.created_at, u.id) < ($4, $5)) \
         ORDER BY u.created_at DESC, u.id DESC LIMIT $6"
    )))
    .bind(contains(&filters.q))
    .bind(filters.plan_id)
    .bind(filters.blocked)
    .bind(filters.cursor.as_ref().map(|c| c.at))
    .bind(filters.cursor.as_ref().map(|c| c.id.clone()))
    .bind(limit + 1)
    .fetch_all(pool)
    .await
    .map_err(db_err)?;
    let mut items = rows.iter().map(user_row).collect::<Result<Vec<_>>>()?;
    let next_cursor = if items.len() as i64 > limit {
        items.truncate(limit as usize);
        items.last().map(|u| Cursor { at: u.created_at, id: u.id.clone() }.encode())
    } else {
        None
    };
    Ok(Page { items, next_cursor })
}

pub(crate) async fn user(pool: &PgPool, user_id: &str) -> Result<Option<AdminUserDetail>> {
    let Some(row) = sqlx::query(AssertSqlSafe(format!("{ADMIN_USERS} WHERE u.id = $1")))
        .bind(user_id)
        .fetch_optional(pool)
        .await
        .map_err(db_err)?
    else {
        return Ok(None);
    };
    let user = user_row(&row)?;
    let workspaces = sqlx::query(
        "SELECT w.id, w.name, w.type, \
                (SELECT COUNT(*) FROM user_workspaces m WHERE m.workspace_id = w.id) AS members, \
                (SELECT COUNT(*) FROM routes r JOIN route_properties p ON p.route_id = r.id \
                 WHERE r.switch = 'main' AND LOWER(p.workspace_id) = w.id::text) AS routes \
         FROM workspaces w JOIN user_workspaces uw ON uw.workspace_id = w.id \
         WHERE uw.user_id = $1 AND uw.role = 'Owner' ORDER BY w.created_at",
    )
    .bind(user_id)
    .fetch_all(pool)
    .await
    .map_err(db_err)?
    .iter()
    .map(|r| {
        Ok(OwnedWorkspace {
            id: r.try_get("id").map_err(db_err)?,
            name: r.try_get("name").map_err(db_err)?,
            kind: r.try_get("type").map_err(db_err)?,
            members: r.try_get("members").map_err(db_err)?,
            routes: r.try_get("routes").map_err(db_err)?,
        })
    })
    .collect::<Result<Vec<_>>>()?;
    Ok(Some(AdminUserDetail { user, workspaces }))
}

pub(crate) async fn routes(pool: &PgPool, filters: &RouteFiltersAdmin) -> Result<Page<AdminRoute>> {
    let limit = filters.limit.clamp(1, 200);
    let (domain_id, domain_name) = match &filters.domain {
        Some(DomainFilter::Id(id)) => (Some(*id), None),
        Some(DomainFilter::Name(name)) => (None, Some(name)),
        None => (None, None),
    };
    let rows = sqlx::query(AssertSqlSafe(format!(
        "{ADMIN_ROUTES} SELECT * FROM admin_routes \
         WHERE ($1::text IS NULL OR effective = $1) \
           AND ($2::text IS NULL OR (status <> 'Active' AND status_reason = $2)) \
           AND ($3::text IS NULL OR owner_id = $3) \
           AND ($4::uuid IS NULL OR domain_id = $4) \
           AND ($5::text IS NULL OR link ILIKE $5 OR dest ILIKE $5 \
                OR domain_name || '/' || LTRIM(link, '/') ILIKE $9) \
           AND ($10::text IS NULL OR LOWER(domain_name) = LOWER($10)) \
           AND ($11::boolean IS NULL OR (status = 'Active' AND decision IS NOT DISTINCT FROM 'allowed') = $11) \
           AND ($12::text IS NULL OR LOWER(workspace_id) = $12) \
           AND ($6::timestamptz IS NULL OR (created_at, id) < ($6, $7)) \
         ORDER BY created_at DESC, id DESC LIMIT $8"
    )))
    .bind(filters.status.map(|s| s.as_str()))
    .bind(&filters.threat)
    .bind(&filters.owner_id)
    .bind(domain_id)
    .bind(contains(&filters.q))
    .bind(filters.cursor.map(|c| c.at))
    .bind(filters.cursor.map(|c| c.id))
    .bind(limit + 1)
    .bind(contains(&filters.q.as_deref().and_then(short_url_text)))
    .bind(domain_name)
    .bind(filters.allowed)
    .bind(filters.workspace_id.map(|w| w.to_string()))
    .persistent(false)
    .fetch_all(pool)
    .await
    .map_err(db_err)?;
    let mut items = rows.iter().map(route_row).collect::<Result<Vec<_>>>()?;
    let next_cursor = if items.len() as i64 > limit {
        items.truncate(limit as usize);
        items.last().map(|r| Cursor { at: r.created_at, id: r.id }.encode())
    } else {
        None
    };
    Ok(Page { items, next_cursor })
}

/// Safety blocks that wait for a decision. Left out while an administrator's
/// block of the route or its Owner stops it anyway.
const WAITING: &str = "waiting_since IS NOT NULL AND status <> 'Active' AND effective <> 'admin'";

pub(crate) async fn reviews(pool: &PgPool, cursor: Option<Cursor>, limit: i64) -> Result<Page<AdminRoute>> {
    let limit = limit.clamp(1, 200);
    let rows = sqlx::query(AssertSqlSafe(format!(
        "{ADMIN_ROUTES} SELECT * FROM admin_routes \
         WHERE {WAITING} AND ($1::timestamptz IS NULL OR (waiting_since, id) > ($1, $2)) \
         ORDER BY waiting_since, id LIMIT $3"
    )))
    .bind(cursor.map(|c| c.at))
    .bind(cursor.map(|c| c.id))
    .bind(limit + 1)
    .persistent(false)
    .fetch_all(pool)
    .await
    .map_err(db_err)?;
    let mut items = rows.iter().map(route_row).collect::<Result<Vec<_>>>()?;
    let next_cursor = if items.len() as i64 > limit {
        items.truncate(limit as usize);
        let last = items.last().and_then(|r| Some((r.safety.as_ref()?.waiting_since?, r.id)));
        last.map(|(at, id)| Cursor { at, id }.encode())
    } else {
        None
    };
    Ok(Page { items, next_cursor })
}

pub(crate) async fn route(pool: &PgPool, route_id: Uuid) -> Result<Option<AdminRoute>> {
    sqlx::query(AssertSqlSafe(format!("{ADMIN_ROUTES} SELECT * FROM admin_routes WHERE id = $1")))
        .bind(route_id)
        .fetch_optional(pool)
        .await
        .map_err(db_err)?
        .as_ref()
        .map(route_row)
        .transpose()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pasted_short_url_is_reduced_to_its_domain_and_path() {
        for (q, text) in [
            ("https://go.acme.com/Spring?utm_source=mail", Some("go.acme.com/Spring")),
            ("HTTP://go.acme.com/spring/#top", Some("go.acme.com/spring")),
            ("acme.com/spr", Some("acme.com/spr")),
            ("spring", Some("spring")),
            ("https://", None),
            ("?id=7", None),
            ("/", None),
        ] {
            assert_eq!(short_url_text(q).as_deref(), text, "{q}");
        }
    }
}
