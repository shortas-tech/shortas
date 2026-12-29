//! Makes sure one copy of the API processes the outbox at a time.
//!
//! The lock is a PostgreSQL advisory lock, which lasts as long as the
//! connection it was taken on. It needs a direct connection: a pooler that
//! shares connections between clients would break it.

use std::{future::Future, time::Duration};

use anyhow::{Context, Result};
use shortas_common::shutdown::CancellationToken;
use sqlx::{postgres::PgConnectOptions, ConnectOptions, Connection, PgConnection};
use tokio::time::timeout;
use tracing::warn;
use uuid::Uuid;

/// Any number no other advisory lock in this database uses.
const LOCK_KEY: i64 = 0x5348_4f52_5441_5301;
/// How often a waiting copy tries to get the lock.
pub(super) const RETRY: Duration = Duration::from_secs(2);
/// The connection counts as lost when an answer takes longer.
const ANSWER_TIMEOUT: Duration = Duration::from_secs(5);
pub(super) const APPLICATION_NAME: &str = "shortas-outbox";

/// Make PostgreSQL notice within 30 seconds that a holder has vanished. The
/// last setting covers answers it is still sending, for which it would
/// otherwise wait about 15 minutes.
const KEEPALIVE: [(&str, &str); 4] = [
    ("tcp_keepalives_idle", "10"),
    ("tcp_keepalives_interval", "5"),
    ("tcp_keepalives_count", "4"),
    ("tcp_user_timeout", "30000"),
];

/// The right to process the outbox. Dropping it gives the right up.
pub(super) struct OutboxLock {
    connection: PgConnection,
}

impl OutboxLock {
    /// Waits for the lock. Returns `None` when asked to stop.
    pub async fn acquire(database: &PgConnectOptions, stop: &CancellationToken) -> Option<Self> {
        let options = database.clone().application_name(APPLICATION_NAME).options(KEEPALIVE);
        let mut waiting = None;
        loop {
            let attempt = async {
                let mut connection = match waiting.take() {
                    Some(connection) => connection,
                    None => answer(options.connect()).await.context("connecting failed")?,
                };
                let taken: bool = answer(
                    sqlx::query_scalar("SELECT pg_try_advisory_lock($1)").bind(LOCK_KEY).fetch_one(&mut connection),
                )
                .await?;
                anyhow::Ok((connection, taken))
            };
            tokio::select! {
                _ = stop.cancelled() => return None,
                result = attempt => match result {
                    Ok((connection, true)) => return Some(Self { connection }),
                    Ok((connection, false)) => waiting = Some(connection),
                    Err(error) => warn!("Failed to ask for the outbox lock: {error:#}"),
                }
            }
            tokio::select! {
                _ = stop.cancelled() => return None,
                _ = tokio::time::sleep(RETRY) => {}
            }
        }
    }

    /// Fails if the lock may be lost.
    pub async fn check(&mut self) -> Result<()> {
        answer(self.connection.ping()).await.context("the outbox lock may be lost")
    }

    /// Marks a pending message as being processed. Returns whether it was
    /// still pending.
    ///
    /// This uses the lock's own connection, so it can't succeed after the
    /// lock was lost, not even late.
    pub async fn start(&mut self, id: Uuid) -> Result<bool> {
        let query = sqlx::query("UPDATE outbox_messages SET status = 'Processing' WHERE id = $1 AND status = 'Pending'");
        let result =
            answer(query.bind(id).execute(&mut self.connection)).await.context("the outbox lock may be lost")?;
        Ok(result.rows_affected() == 1)
    }

    /// Gives the lock up, so that another copy can take it at once.
    pub async fn release(self) {
        if let Err(error) = answer(self.connection.close()).await {
            warn!("Failed to close the outbox lock's connection: {error:#}");
        }
    }
}

async fn answer<T>(query: impl Future<Output = sqlx::Result<T>>) -> Result<T> {
    Ok(timeout(ANSWER_TIMEOUT, query).await.context("PostgreSQL did not answer")??)
}
