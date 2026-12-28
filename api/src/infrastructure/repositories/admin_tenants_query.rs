//! Domains and workspaces of every tenant, for the admin panel. Read-only.
//!
//! The lists choose their page first and count routes and members only for
//! the rows on it.

use sqlx::postgres::PgRow;
use sqlx::{AssertSqlSafe, PgPool, Row};
use uuid::Uuid;

use super::admin_query::{contains, db_err};
use crate::domain::entities::{ApiError, Result};
use crate::domain::traits::{
    AdminDomain, AdminInvitation, AdminMember, AdminWorkspace, Cursor, DnsStatus, DomainFiltersAdmin, Page, WorkspaceFilters,
};

/// A page of `rows`, read with one row more than `limit` to know whether
/// another page follows the one ending at `at`.
fn page<T>(rows: &[PgRow], limit: i64, item: fn(&PgRow) -> Result<T>, at: fn(&PgRow) -> Result<Cursor>) -> Result<Page<T>> {
    let shown = &rows[..rows.len().min(limit as usize)];
    let next_cursor = match shown.last() {
        Some(last) if rows.len() > shown.len() => Some(at(last)?.encode()),
        _ => None,
    };
    Ok(Page { items: shown.iter().map(item).collect::<Result<_>>()?, next_cursor })
}

fn created(row: &PgRow) -> Result<Cursor> {
    Ok(Cursor { at: row.try_get("created_at").map_err(db_err)?, id: row.try_get("id").map_err(db_err)? })
}

/// `route_domains` as `d` with its status and, unless shared, its owner.
const DOMAINS: &str = "\
SELECT d.id, d.name, d.txt_challenge_value, d.suspended_by_plan, d.created_at, \
       s.dns_status, CASE WHEN NOT d.is_shared THEN d.verification_reason END AS dns_reason, \
       CASE WHEN NOT d.is_shared THEN d.last_verification_check END AS last_check_at, \
       CASE WHEN NOT d.is_shared THEN d.next_verification_check END AS next_check_at, \
       CASE WHEN NOT d.is_shared THEN d.owner_id END AS owner_id, \
       o.email AS owner_email, o.blocked_at IS NOT NULL AS owner_blocked \
FROM route_domains d \
CROSS JOIN LATERAL (SELECT CASE \
    WHEN d.is_shared THEN 'shared' \
    WHEN d.verification_status = 'Verified' THEN 'verified' \
    WHEN d.verification_status = 'Failed' THEN 'failed' \
    ELSE 'pending' END AS dns_status) s \
LEFT JOIN users o ON o.id = d.owner_id AND NOT d.is_shared ";

const DOMAIN_ROUTES: &str = "(SELECT COUNT(*) FROM routes r WHERE r.domain_id = page.id AND r.switch = 'main') AS routes";

fn domain_row(row: &PgRow) -> Result<AdminDomain> {
    let status: String = row.try_get("dns_status").map_err(db_err)?;
    Ok(AdminDomain {
        id: row.try_get("id").map_err(db_err)?,
        name: row.try_get("name").map_err(db_err)?,
        dns_status: DnsStatus::parse(&status).ok_or_else(|| ApiError::internal("Unknown DNS status"))?,
        dns_reason: row.try_get("dns_reason").map_err(db_err)?,
        last_check_at: row.try_get("last_check_at").map_err(db_err)?,
        next_check_at: row.try_get("next_check_at").map_err(db_err)?,
        plan_suspended: row.try_get("suspended_by_plan").map_err(db_err)?,
        owner_id: row.try_get("owner_id").map_err(db_err)?,
        owner_email: row.try_get("owner_email").map_err(db_err)?,
        owner_blocked: row.try_get("owner_blocked").map_err(db_err)?,
        routes: row.try_get("routes").map_err(db_err)?,
        created_at: row.try_get("created_at").map_err(db_err)?,
    })
}

pub(crate) async fn domains(pool: &PgPool, filters: &DomainFiltersAdmin) -> Result<Page<AdminDomain>> {
    let limit = filters.limit.clamp(1, 200);
    let rows = sqlx::query(AssertSqlSafe(format!(
        "WITH page AS ({DOMAINS} \
         WHERE ($1::text IS NULL OR d.name ILIKE $1 OR o.email ILIKE $1) \
           AND ($2::text IS NULL OR s.dns_status = $2) \
           AND ($3::bool IS NULL OR d.suspended_by_plan = $3) \
           AND ($4::text IS NULL OR (d.owner_id = $4 AND NOT d.is_shared)) \
           AND ($5::timestamptz IS NULL OR (d.created_at, d.id) < ($5, $6)) \
         ORDER BY d.created_at DESC, d.id DESC LIMIT $7) \
         SELECT page.*, {DOMAIN_ROUTES} FROM page ORDER BY created_at DESC, id DESC"
    )))
    .bind(contains(&filters.q))
    .bind(filters.dns_status.map(|s| s.as_str()))
    .bind(filters.suspended)
    .bind(&filters.owner_id)
    .bind(filters.cursor.map(|c| c.at))
    .bind(filters.cursor.map(|c| c.id))
    .bind(limit + 1)
    .fetch_all(pool)
    .await
    .map_err(db_err)?;
    page(&rows, limit, domain_row, created)
}

pub(crate) async fn domain(pool: &PgPool, id: Uuid) -> Result<Option<(AdminDomain, Option<String>)>> {
    sqlx::query(AssertSqlSafe(format!("WITH page AS ({DOMAINS} WHERE d.id = $1) SELECT page.*, {DOMAIN_ROUTES} FROM page")))
        .bind(id)
        .fetch_optional(pool)
        .await
        .map_err(db_err)?
        .map(|row| Ok((domain_row(&row)?, row.try_get("txt_challenge_value").map_err(db_err)?)))
        .transpose()
}

/// `workspaces` as `w` with its Owner as `o`, if it has one.
const WORKSPACES: &str = "\
SELECT w.id, w.name, w.type, w.suspended_by_plan, w.created_at, \
       ow.user_id AS owner_id, o.email AS owner_email, o.blocked_at IS NOT NULL AS owner_blocked \
FROM workspaces w \
LEFT JOIN LATERAL (SELECT uw.user_id FROM user_workspaces uw \
                   WHERE uw.workspace_id = w.id AND uw.role = 'Owner' LIMIT 1) ow ON TRUE \
LEFT JOIN users o ON o.id = ow.user_id ";

/// Workspace ids of routes are text of any case.
const WORKSPACE_COUNTS: &str = "\
(SELECT COUNT(*) FROM user_workspaces m WHERE m.workspace_id = page.id) AS members, \
(SELECT COUNT(*) FROM route_properties p JOIN routes r ON r.id = p.route_id \
 WHERE LOWER(p.workspace_id) = page.id::text AND r.switch = 'main') AS routes";

fn workspace_row(row: &PgRow) -> Result<AdminWorkspace> {
    Ok(AdminWorkspace {
        id: row.try_get("id").map_err(db_err)?,
        name: row.try_get("name").map_err(db_err)?,
        kind: row.try_get("type").map_err(db_err)?,
        owner_id: row.try_get("owner_id").map_err(db_err)?,
        owner_email: row.try_get("owner_email").map_err(db_err)?,
        owner_blocked: row.try_get("owner_blocked").map_err(db_err)?,
        members: row.try_get("members").map_err(db_err)?,
        routes: row.try_get("routes").map_err(db_err)?,
        plan_suspended: row.try_get("suspended_by_plan").map_err(db_err)?,
        created_at: row.try_get("created_at").map_err(db_err)?,
    })
}

pub(crate) async fn workspaces(pool: &PgPool, filters: &WorkspaceFilters) -> Result<Page<AdminWorkspace>> {
    let limit = filters.limit.clamp(1, 200);
    let rows = sqlx::query(AssertSqlSafe(format!(
        "WITH page AS ({WORKSPACES} \
         WHERE ($1::text IS NULL OR w.name ILIKE $1 OR o.email ILIKE $1) \
           AND ($2::bool IS NULL OR w.suspended_by_plan = $2) \
           AND ($3::text IS NULL OR ow.user_id = $3) \
           AND ($4::timestamptz IS NULL OR (w.created_at, w.id) < ($4, $5)) \
         ORDER BY w.created_at DESC, w.id DESC LIMIT $6) \
         SELECT page.*, {WORKSPACE_COUNTS} FROM page ORDER BY created_at DESC, id DESC"
    )))
    .bind(contains(&filters.q))
    .bind(filters.suspended)
    .bind(&filters.owner_id)
    .bind(filters.cursor.map(|c| c.at))
    .bind(filters.cursor.map(|c| c.id))
    .bind(limit + 1)
    .fetch_all(pool)
    .await
    .map_err(db_err)?;
    page(&rows, limit, workspace_row, created)
}

pub(crate) async fn workspace(pool: &PgPool, id: Uuid) -> Result<Option<AdminWorkspace>> {
    sqlx::query(AssertSqlSafe(format!("WITH page AS ({WORKSPACES} WHERE w.id = $1) SELECT page.*, {WORKSPACE_COUNTS} FROM page")))
        .bind(id)
        .fetch_optional(pool)
        .await
        .map_err(db_err)?
        .map(|row| workspace_row(&row))
        .transpose()
}

/// `NotFound` if there is no such workspace; asked only when nothing of it
/// was found.
async fn known_workspace(pool: &PgPool, id: Uuid) -> Result<()> {
    let known: bool = sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM workspaces WHERE id = $1)")
        .bind(id)
        .fetch_one(pool)
        .await
        .map_err(db_err)?;
    known.then_some(()).ok_or_else(|| ApiError::not_found("Workspace", &id.to_string()))
}

pub(crate) async fn members(pool: &PgPool, workspace: Uuid, cursor: Option<Cursor>, limit: i64) -> Result<Page<AdminMember>> {
    let limit = limit.clamp(1, 200);
    let rows = sqlx::query(
        "SELECT m.id, m.user_id, m.role, m.joined_at, m.suspended_by_plan, u.email, u.name \
         FROM user_workspaces m LEFT JOIN users u ON u.id = m.user_id \
         WHERE m.workspace_id = $1 AND ($2::timestamptz IS NULL OR (m.joined_at, m.id) > ($2, $3)) \
         ORDER BY m.joined_at, m.id LIMIT $4",
    )
    .bind(workspace)
    .bind(cursor.map(|c| c.at))
    .bind(cursor.map(|c| c.id))
    .bind(limit + 1)
    .fetch_all(pool)
    .await
    .map_err(db_err)?;
    if rows.is_empty() {
        known_workspace(pool, workspace).await?;
    }
    let item = |row: &PgRow| {
        Ok(AdminMember {
            user_id: row.try_get("user_id").map_err(db_err)?,
            email: row.try_get("email").map_err(db_err)?,
            name: row.try_get("name").map_err(db_err)?,
            role: row.try_get("role").map_err(db_err)?,
            joined_at: row.try_get("joined_at").map_err(db_err)?,
            plan_suspended: row.try_get("suspended_by_plan").map_err(db_err)?,
        })
    };
    page(&rows, limit, item, |row| {
        Ok(Cursor { at: row.try_get("joined_at").map_err(db_err)?, id: row.try_get("id").map_err(db_err)? })
    })
}

/// Names its columns, so that the token's hash is never read. Expired
/// invitations are marked only later, so their expiry is checked too.
pub(crate) async fn invitations(pool: &PgPool, workspace: Uuid, cursor: Option<Cursor>, limit: i64) -> Result<Page<AdminInvitation>> {
    let limit = limit.clamp(1, 200);
    let rows = sqlx::query(
        "SELECT i.id, i.invited_email, i.role, i.invited_by, i.created_at, i.expires_at, u.email AS invited_by_email \
         FROM workspace_invitations i LEFT JOIN users u ON u.id = i.invited_by \
         WHERE i.workspace_id = $1 AND i.status = 'Pending' AND i.expires_at > NOW() \
           AND ($2::timestamptz IS NULL OR (i.created_at, i.id) < ($2, $3)) \
         ORDER BY i.created_at DESC, i.id DESC LIMIT $4",
    )
    .bind(workspace)
    .bind(cursor.map(|c| c.at))
    .bind(cursor.map(|c| c.id))
    .bind(limit + 1)
    .fetch_all(pool)
    .await
    .map_err(db_err)?;
    if rows.is_empty() {
        known_workspace(pool, workspace).await?;
    }
    let item = |row: &PgRow| {
        Ok(AdminInvitation {
            id: row.try_get("id").map_err(db_err)?,
            email: row.try_get("invited_email").map_err(db_err)?,
            role: row.try_get("role").map_err(db_err)?,
            invited_by: row.try_get("invited_by").map_err(db_err)?,
            invited_by_email: row.try_get("invited_by_email").map_err(db_err)?,
            created_at: row.try_get("created_at").map_err(db_err)?,
            expires_at: row.try_get("expires_at").map_err(db_err)?,
        })
    };
    page(&rows, limit, item, created)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::traits::RouteFiltersAdmin;
    use crate::infrastructure::repositories::admin_query;
    use crate::infrastructure::repositories::conversion_repo::tests::test_pool;
    use crate::infrastructure::repositories::plan_repo::tests::{insert_user, owned_workspace};

    /// A domain created `age` seconds before a fixed time.
    async fn own_domain(pool: &PgPool, owner: &str, status: &str, age: i32) -> (Uuid, String) {
        let (id, name) = (Uuid::new_v4(), format!("go-{}.acme.test", Uuid::new_v4().simple()));
        sqlx::query(
            "INSERT INTO route_domains (id, name, owner_id, verification_status, verification_reason, txt_challenge_value, created_at) \
             VALUES ($1, $2, $3, $4, 'txt_record_missing', 'shortas-verify=1', '2026-01-01T00:00:00Z'::timestamptz - make_interval(secs => $5))",
        )
        .bind(id).bind(&name).bind(owner).bind(status).bind(age as f64)
        .execute(pool).await.unwrap();
        (id, name)
    }

    /// A route with a variant, on `domain` and in `workspace` as spelled.
    async fn route(pool: &PgPool, domain: Option<Uuid>, workspace: Option<String>, owner: &str) {
        let link = Uuid::new_v4().to_string();
        for switch in ["main", "b"] {
            let id = Uuid::new_v4();
            sqlx::query("INSERT INTO routes (id, switch, link, domain_id) VALUES ($1, $2, $3, $4)")
                .bind(id).bind(switch).bind(&link).bind(domain).execute(pool).await.unwrap();
            sqlx::query("INSERT INTO route_properties (id, route_id, workspace_id, owner_id) VALUES ($1, $2, $3, $4)")
                .bind(Uuid::new_v4()).bind(id).bind(&workspace).bind(owner).execute(pool).await.unwrap();
        }
    }

    fn of(owner: &str) -> DomainFiltersAdmin {
        DomainFiltersAdmin { owner_id: Some(owner.into()), limit: 50, ..Default::default() }
    }

    async fn names(pool: &PgPool, filters: DomainFiltersAdmin) -> Vec<String> {
        domains(pool, &filters).await.unwrap().items.into_iter().map(|d| d.name).collect()
    }

    #[tokio::test]
    #[ignore = "needs PostgreSQL"]
    async fn domains_are_filtered_and_searched() {
        let pool = test_pool().await;
        let (owner, other) = (insert_user(&pool).await, insert_user(&pool).await);
        let (verified_id, verified) = own_domain(&pool, &owner, "Verified", 1).await;
        let (_, failed) = own_domain(&pool, &owner, "Failed", 2).await;
        let (_, pending) = own_domain(&pool, &owner, "Pending", 3).await;
        let (_, elsewhere) = own_domain(&pool, &other, "Failed", 4).await;
        sqlx::query("UPDATE route_domains SET suspended_by_plan = TRUE WHERE name = $1").bind(&failed).execute(&pool).await.unwrap();
        sqlx::query("UPDATE users SET blocked_at = NOW() WHERE id = $1").bind(&owner).execute(&pool).await.unwrap();
        route(&pool, Some(verified_id), None, &owner).await;
        route(&pool, Some(verified_id), None, &other).await;

        let all = domains(&pool, &of(&owner)).await.unwrap().items;
        assert_eq!(all.iter().map(|d| &d.name).collect::<Vec<_>>(), [&verified, &failed, &pending], "newest first");
        assert_eq!(all.iter().map(|d| d.routes).collect::<Vec<_>>(), [2, 0, 0], "of any owner, variants not counted");
        assert_eq!(all[1].dns_reason.as_deref(), Some("txt_record_missing"));
        assert!(all[1].plan_suspended && !all[0].plan_suspended && all[0].owner_blocked);
        assert_eq!(all[0].owner_email, Some(format!("{owner}@example.test")));

        for (status, name) in [(DnsStatus::Verified, &verified), (DnsStatus::Failed, &failed), (DnsStatus::Pending, &pending)] {
            assert_eq!(names(&pool, DomainFiltersAdmin { dns_status: Some(status), ..of(&owner) }).await, [name.clone()]);
        }
        assert_eq!(names(&pool, DomainFiltersAdmin { suspended: Some(true), ..of(&owner) }).await, [failed.clone()]);
        assert_eq!(names(&pool, DomainFiltersAdmin { suspended: Some(false), ..of(&owner) }).await.len(), 2);

        let search = |q: String| names(&pool, DomainFiltersAdmin { q: Some(q), limit: 50, ..Default::default() });
        assert_eq!(search(elsewhere[3..].to_uppercase()).await, [elsewhere.clone()], "part of the name, any case");
        assert_eq!(search(other.clone()).await, [elsewhere.clone()], "the owner's email");
        assert!(search(elsewhere.replace("go-", "go_")).await.is_empty(), "_ is taken literally");
        assert!(search(elsewhere.replace("go-", "%")).await.is_empty(), "% is taken literally");
    }

    #[tokio::test]
    #[ignore = "needs PostgreSQL"]
    async fn shared_domains_are_neither_verified_nor_owned() {
        let pool = test_pool().await;
        let system = format!("system-{}", Uuid::new_v4());
        let (id, name) = own_domain(&pool, &system, "Verified", 0).await;
        sqlx::query("UPDATE route_domains SET is_shared = TRUE, txt_challenge_value = NULL, last_verification_check = NOW() WHERE id = $1")
            .bind(id).execute(&pool).await.unwrap();
        let (shared, txt) = domain(&pool, id).await.unwrap().unwrap();
        assert_eq!((shared.dns_status, shared.owner_id, txt), (DnsStatus::Shared, None, None));
        assert_eq!((shared.dns_reason, shared.last_check_at), (None, None));
        let find = |s| names(&pool, DomainFiltersAdmin { q: Some(name.clone()), dns_status: Some(s), limit: 50, ..Default::default() });
        assert!(find(DnsStatus::Verified).await.is_empty());
        assert_eq!(find(DnsStatus::Shared).await, [name.clone()]);
        assert!(names(&pool, of(&system)).await.is_empty());
    }

    #[tokio::test]
    #[ignore = "needs PostgreSQL"]
    async fn one_domain_or_none() {
        let pool = test_pool().await;
        let owner = insert_user(&pool).await;
        let (id, name) = own_domain(&pool, &owner, "Failed", 0).await;
        let (found, txt) = domain(&pool, id).await.unwrap().unwrap();
        assert_eq!((found.name, txt.as_deref()), (name, Some("shortas-verify=1")));
        assert!(domain(&pool, Uuid::new_v4()).await.unwrap().is_none());
    }

    #[tokio::test]
    #[ignore = "needs PostgreSQL"]
    async fn pages_split_equal_creation_times() {
        let pool = test_pool().await;
        let owner = insert_user(&pool).await;
        let mut ids = Vec::new();
        for _ in 0..5 {
            ids.push(own_domain(&pool, &owner, "Pending", 0).await.0);
        }
        ids.sort_by(|a, b| b.cmp(a));
        let (mut seen, mut cursor) = (Vec::new(), None);
        for expected in [2, 2, 1] {
            let page = domains(&pool, &DomainFiltersAdmin { limit: 2, cursor, ..of(&owner) }).await.unwrap();
            assert_eq!(page.items.len(), expected);
            seen.extend(page.items.iter().map(|d| d.id));
            cursor = page.next_cursor.map(|c| Cursor::parse(&c).unwrap());
        }
        assert!(cursor.is_none());
        assert_eq!(seen, ids);
    }

    #[tokio::test]
    #[ignore = "needs PostgreSQL"]
    async fn workspaces_come_with_owner_and_counts() {
        let pool = test_pool().await;
        let (owner, member) = (insert_user(&pool).await, insert_user(&pool).await);
        let (first, second) = (owned_workspace(&pool, &owner, "User").await, owned_workspace(&pool, &owner, "User").await);
        let name = format!("Marketing 100% {}", Uuid::new_v4());
        sqlx::query("UPDATE workspaces SET name = $2, suspended_by_plan = TRUE WHERE id = $1")
            .bind(first).bind(&name).execute(&pool).await.unwrap();
        sqlx::query("INSERT INTO user_workspaces (id, user_id, workspace_id, role) VALUES ($1, $2, $3, 'Member')")
            .bind(Uuid::new_v4()).bind(&member).bind(first).execute(&pool).await.unwrap();
        route(&pool, None, Some(first.to_string()), &owner).await;
        route(&pool, None, Some(first.to_string().to_uppercase()), &member).await;

        let mine = WorkspaceFilters { owner_id: Some(owner.clone()), limit: 50, ..Default::default() };
        let list = |f: WorkspaceFilters| {
            let pool = &pool;
            async move { workspaces(pool, &f).await.unwrap().items.into_iter().map(|w| w.id).collect::<Vec<_>>() }
        };
        assert_eq!(list(mine.clone()).await, [second, first], "newest first");
        assert_eq!(list(WorkspaceFilters { suspended: Some(true), ..mine.clone() }).await, [first]);
        assert_eq!(list(WorkspaceFilters { suspended: Some(false), ..mine }).await, [second]);
        let search = |q: &str| list(WorkspaceFilters { q: Some(q.into()), limit: 50, ..Default::default() });
        assert_eq!(search(&name.to_lowercase()).await, [first]);
        assert_eq!(search(&owner).await, [second, first], "the owner's email");
        assert!(search(&member).await.is_empty(), "a member's email is not searched");
        assert!(search(&name.replace("100%", "%")).await.is_empty(), "% is taken literally");

        let found = workspace(&pool, first).await.unwrap().unwrap();
        assert_eq!((found.members, found.routes), (2, 2), "ids of any case, variants not counted");
        assert_eq!(found.owner_email, Some(format!("{owner}@example.test")));
        assert!(found.plan_suspended && !found.owner_blocked);
        assert!(workspace(&pool, Uuid::new_v4()).await.unwrap().is_none());

        let in_first = RouteFiltersAdmin { workspace_id: Some(first), limit: 50, ..Default::default() };
        assert_eq!(admin_query::routes(&pool, &in_first).await.unwrap().items.len(), 2);
        let status = |s| RouteFiltersAdmin { status: Some(s), ..in_first.clone() };
        use crate::domain::traits::EffectiveStatus::{Active, Plan};
        assert_eq!(admin_query::routes(&pool, &status(Active)).await.unwrap().items.len(), 2);
        assert!(admin_query::routes(&pool, &status(Plan)).await.unwrap().items.is_empty());
        let in_second = RouteFiltersAdmin { workspace_id: Some(second), limit: 50, ..Default::default() };
        assert!(admin_query::routes(&pool, &in_second).await.unwrap().items.is_empty());
    }

    #[tokio::test]
    #[ignore = "needs PostgreSQL"]
    async fn a_workspace_without_an_owner_is_listed() {
        let pool = test_pool().await;
        let owner = insert_user(&pool).await;
        let id = owned_workspace(&pool, &owner, "User").await;
        let name = Uuid::new_v4().to_string();
        sqlx::query("UPDATE workspaces SET name = $2 WHERE id = $1").bind(id).bind(&name).execute(&pool).await.unwrap();
        sqlx::query("DELETE FROM user_workspaces WHERE workspace_id = $1").bind(id).execute(&pool).await.unwrap();
        let found = workspaces(&pool, &WorkspaceFilters { q: Some(name), limit: 50, ..Default::default() }).await.unwrap().items;
        assert_eq!(found.len(), 1);
        assert_eq!((&found[0].owner_id, found[0].members, found[0].owner_blocked), (&None, 0, false));
        assert!(members(&pool, id, None, 50).await.unwrap().items.is_empty(), "known, but empty");
    }

    #[tokio::test]
    #[ignore = "needs PostgreSQL"]
    async fn members_are_paged_with_their_suspension() {
        let pool = test_pool().await;
        let owner = insert_user(&pool).await;
        let id = owned_workspace(&pool, &owner, "User").await;
        let mut users = vec![owner];
        for i in 1..=4 {
            let user = if i == 4 { format!("gone-{}", Uuid::new_v4()) } else { insert_user(&pool).await };
            sqlx::query(
                "INSERT INTO user_workspaces (id, user_id, workspace_id, role, suspended_by_plan, joined_at) \
                 VALUES ($1, $2, $3, 'Member', $4, NOW() + make_interval(mins => $5))",
            )
            .bind(Uuid::new_v4()).bind(&user).bind(id).bind(i == 2).bind(i)
            .execute(&pool).await.unwrap();
            users.push(user);
        }
        let first = members(&pool, id, None, 3).await.unwrap();
        let next = Cursor::parse(first.next_cursor.as_deref().unwrap()).unwrap();
        let rest = members(&pool, id, Some(next), 3).await.unwrap();
        assert!(rest.next_cursor.is_none());
        let all: Vec<_> = first.items.into_iter().chain(rest.items).collect();
        assert_eq!(all.iter().map(|m| m.user_id.clone()).collect::<Vec<_>>(), users, "longest-standing first");
        assert_eq!(all.iter().map(|m| m.plan_suspended).collect::<Vec<_>>(), [false, false, true, false, false]);
        assert_eq!((all[0].role.as_str(), all[4].email.as_deref()), ("Owner", None));
        assert_eq!(members(&pool, Uuid::new_v4(), None, 3).await.unwrap_err().status_code(), 404);
    }

    #[tokio::test]
    #[ignore = "needs PostgreSQL"]
    async fn only_invitations_that_can_be_accepted_are_listed_without_their_hash() {
        let pool = test_pool().await;
        let owner = insert_user(&pool).await;
        let id = owned_workspace(&pool, &owner, "User").await;
        for (email, status, days) in
            [("ana@example.test", "Pending", 3), ("late@example.test", "Pending", -1), ("no@example.test", "Declined", 3)]
        {
            sqlx::query(
                "INSERT INTO workspace_invitations (id, workspace_id, invited_email, role, invited_by, token_hash, status, expires_at) \
                 VALUES ($1, $2, $3, 'Member', $4, $5, $6, NOW() + make_interval(days => $7))",
            )
            .bind(Uuid::new_v4()).bind(id).bind(email).bind(&owner).bind(format!("hash-{}", Uuid::new_v4())).bind(status).bind(days)
            .execute(&pool).await.unwrap();
        }
        let page = invitations(&pool, id, None, 50).await.unwrap();
        assert_eq!(page.items.iter().map(|i| i.email.as_str()).collect::<Vec<_>>(), ["ana@example.test"]);
        assert_eq!(page.items[0].invited_by_email, Some(format!("{owner}@example.test")));
        let sent = serde_json::to_string(&page).unwrap().to_lowercase();
        assert!(!sent.contains("hash") && !sent.contains("token"), "{sent}");
        assert_eq!(invitations(&pool, Uuid::new_v4(), None, 3).await.unwrap_err().status_code(), 404);
    }
}
