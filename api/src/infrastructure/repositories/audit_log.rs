//! The admin audit log table. Rows are only ever inserted: nothing here
//! updates or deletes them.

use sqlx::postgres::PgRow;
use sqlx::{PgPool, Postgres, Row, Transaction};

use crate::domain::entities::{ApiError, AuditEntry, Result};
use crate::domain::traits::{AuditFilters, Cursor, Page};

fn db_err(e: sqlx::Error) -> ApiError {
    ApiError::internal(e.to_string())
}

/// Record `entry` inside the transaction of the change it describes, so that
/// the change is not applied without its entry.
pub(crate) async fn record(tx: &mut Transaction<'_, Postgres>, entry: &AuditEntry) -> Result<()> {
    sqlx::query(
        "INSERT INTO admin_audit_log \
            (id, at, actor_id, actor_email, action, target_type, target_id, before, after, reason) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)",
    )
    .bind(entry.id)
    .bind(entry.at)
    .bind(&entry.actor_id)
    .bind(&entry.actor_email)
    .bind(&entry.action)
    .bind(&entry.target_type)
    .bind(&entry.target_id)
    .bind(&entry.before)
    .bind(&entry.after)
    .bind(&entry.reason)
    .execute(&mut **tx)
    .await
    .map_err(db_err)?;
    Ok(())
}

fn map_row(row: &PgRow) -> Result<AuditEntry> {
    Ok(AuditEntry {
        id: row.try_get("id").map_err(db_err)?,
        at: row.try_get("at").map_err(db_err)?,
        actor_id: row.try_get("actor_id").map_err(db_err)?,
        actor_email: row.try_get("actor_email").map_err(db_err)?,
        action: row.try_get("action").map_err(db_err)?,
        target_type: row.try_get("target_type").map_err(db_err)?,
        target_id: row.try_get("target_id").map_err(db_err)?,
        target_label: row.try_get("target_label").map_err(db_err)?,
        before: row.try_get("before").map_err(db_err)?,
        after: row.try_get("after").map_err(db_err)?,
        reason: row.try_get("reason").map_err(db_err)?,
    })
}

/// Entries matching `filters`, newest first, one page at a time.
pub(crate) async fn list(pool: &PgPool, filters: &AuditFilters) -> Result<Page<AuditEntry>> {
    let limit = filters.limit.clamp(1, 200);
    let rows = sqlx::query(
        "SELECT l.*, CASE l.target_type \
                WHEN 'user' THEN (SELECT u.email FROM users u WHERE u.id = l.target_id) \
                WHEN 'route' THEN ( \
                    SELECT CASE WHEN d.name IS NULL THEN r.link \
                                ELSE 'https://' || d.name || '/' || LTRIM(r.link, '/') END \
                    FROM routes r LEFT JOIN route_domains d ON d.id = r.domain_id \
                    WHERE r.id::text = l.target_id AND r.switch = 'main') \
                WHEN 'plan' THEN COALESCE( \
                    (SELECT p.name FROM plans p WHERE p.id::text = l.target_id), \
                    l.before->>'name', l.after->>'name') \
            END AS target_label \
         FROM admin_audit_log l \
         WHERE ($1::text IS NULL OR actor_id = $1) \
           AND ($2::text IS NULL OR action = $2) \
           AND ($3::text IS NULL OR target_type = $3) \
           AND ($4::text IS NULL OR target_id = $4) \
           AND ($5::timestamptz IS NULL OR at >= $5) \
           AND ($6::timestamptz IS NULL OR at < $6) \
           AND ($7::timestamptz IS NULL OR (at, id) < ($7, $8)) \
         ORDER BY at DESC, id DESC \
         LIMIT $9",
    )
    .bind(&filters.actor_id)
    .bind(&filters.action)
    .bind(&filters.target_type)
    .bind(&filters.target_id)
    .bind(filters.from)
    .bind(filters.to)
    .bind(filters.cursor.map(|c| c.at))
    .bind(filters.cursor.map(|c| c.id))
    .bind(limit + 1)
    .fetch_all(pool)
    .await
    .map_err(db_err)?;
    let mut items = rows.iter().map(map_row).collect::<Result<Vec<_>>>()?;
    let next_cursor = if items.len() as i64 > limit {
        items.truncate(limit as usize);
        items.last().map(|e| Cursor { at: e.at, id: e.id }.encode())
    } else {
        None
    };
    Ok(Page { items, next_cursor })
}
