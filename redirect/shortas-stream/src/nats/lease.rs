//! Makes sure one process reads a stream at a time, and keeps its position.
//!
//! Both are one value in a key-value bucket. NATS replaces a value only if it
//! is still the one that the writer knows, so a process that stalled and lost
//! the lease can't move its successor's position. Every commit renews the
//! lease.

use std::{sync::Arc, time::Duration};

use anyhow::{bail, Context, Result};
use async_nats::jetstream::kv::{CreateErrorKind, Entry, Operation, Store, UpdateErrorKind};
use serde::{Deserialize, Serialize};
use tokio::{
    sync::Mutex,
    time::{sleep, timeout, Instant},
};
use tokio_util::{sync::CancellationToken, task::AbortOnDropHandle};

const ATTEMPT_TIMEOUT: Duration = Duration::from_secs(5);
const RETRY_DELAY: Duration = Duration::from_millis(100);
const MAX_RETRY_DELAY: Duration = Duration::from_secs(1);

#[derive(Debug, Clone, Copy)]
pub struct LeaseTimes {
    /// How long a lease lasts without being written. Longer than NATS needs to
    /// choose a new leader.
    pub expiry: Duration,
    pub renew: Duration,
    /// How often a waiting process looks at the lease.
    pub poll: Duration,
}

impl Default for LeaseTimes {
    fn default() -> Self {
        Self {
            expiry: Duration::from_secs(30),
            renew: Duration::from_secs(10),
            poll: Duration::from_secs(2),
        }
    }
}

/// The last handled record.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Position {
    /// When the stream was created. One created again starts from 1.
    pub stream: String,
    pub sequence: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Value {
    /// The process that reads the stream.
    owner: Option<String>,
    position: Option<Position>,
}

/// The value as this process wrote it last.
struct Written {
    value: Value,
    revision: u64,
    /// From before it was sent.
    at: Instant,
}

struct Shared {
    store: Store,
    key: String,
    owner: String,
    expiry: Duration,
    written: Mutex<Written>,
    lost: CancellationToken,
}

/// The right to read a stream. Renewed in the background until dropped.
pub struct Lease {
    shared: Arc<Shared>,
    renewing: AbortOnDropHandle<()>,
}

impl Lease {
    /// Waits until no other process has the lease, then takes it. `None` when
    /// `token` was cancelled first. A lease that `owner` still has is taken at
    /// once: it is left from before an error.
    pub async fn acquire(
        store: Store,
        key: &str,
        owner: &str,
        times: LeaseTimes,
        token: &CancellationToken,
    ) -> Result<Option<Self>> {
        // The other process's value, and since when it hasn't changed. Only
        // this process's clock counts.
        let mut seen: Option<(u64, Instant)> = None;
        let mut waiting = false;
        loop {
            // Not interrupted between taking the lease and knowing about it.
            if token.is_cancelled() {
                return Ok(None);
            }
            let entry = entry(&store, key).await?;
            let free = match &entry {
                None => true,
                Some((_, value)) if value.owner.as_deref().is_none_or(|other| other == owner) => true,
                Some((revision, _)) => match seen {
                    Some((known, since)) if known == *revision => since.elapsed() >= times.expiry,
                    _ => {
                        seen = Some((*revision, Instant::now()));
                        false
                    }
                },
            };
            if free {
                let position = entry.as_ref().and_then(|(_, value)| value.position.clone());
                let value = Value { owner: Some(owner.to_string()), position };
                let at = Instant::now();
                if let Some(revision) = replace(&store, key, &value, entry.map(|(revision, _)| revision)).await? {
                    tracing::info!(key, revision, "Took the lease of the stream");
                    let shared = Arc::new(Shared {
                        store,
                        key: key.to_string(),
                        owner: owner.to_string(),
                        expiry: times.expiry,
                        written: Mutex::new(Written { value, revision, at }),
                        lost: CancellationToken::new(),
                    });
                    let renewing = AbortOnDropHandle::new(tokio::spawn(renew(shared.clone(), times.renew)));
                    return Ok(Some(Self { shared, renewing }));
                }
            }
            if !waiting {
                tracing::info!(key, "Another process reads the stream; waiting for its lease");
                waiting = true;
            }
            tokio::select! {
                _ = token.cancelled() => {}
                _ = sleep(times.poll) => {}
            }
        }
    }

    /// Cancelled once the lease is, or may be, another process's.
    pub fn lost(&self) -> &CancellationToken {
        &self.shared.lost
    }

    pub async fn position(&self) -> Option<Position> {
        self.shared.written.lock().await.value.position.clone()
    }

    /// Stores the position, unless another process has the lease by now. Tries
    /// until the lease expires.
    pub async fn commit(&self, position: Position) -> Result<()> {
        let mut written = self.shared.written.lock().await;
        let value = Value { owner: Some(self.shared.owner.clone()), position: Some(position) };
        self.shared.write(&mut written, value).await.context("the position was not committed")
    }

    /// Lets another process take the lease at once.
    pub async fn release(self) {
        self.renewing.abort();
        if self.shared.lost.is_cancelled() {
            return;
        }
        let released = timeout(ATTEMPT_TIMEOUT, async {
            let mut written = self.shared.written.lock().await;
            let value = Value { owner: None, position: written.value.position.clone() };
            self.shared.write(&mut written, value).await
        });
        match released.await {
            Ok(Ok(())) => tracing::info!(key = self.shared.key, "Released the lease of the stream"),
            _ => tracing::warn!(key = self.shared.key, "Releasing the lease failed; it will expire"),
        }
    }
}

impl Shared {
    /// Replaces the value until it worked, or the lease is lost.
    async fn write(&self, written: &mut Written, value: Value) -> Result<()> {
        let mut delay = RETRY_DELAY;
        loop {
            if self.lost.is_cancelled() {
                bail!("another process may read the stream now");
            }
            let at = Instant::now();
            let left = (written.at + self.expiry).saturating_duration_since(at);
            if left.is_zero() {
                self.lost.cancel();
                bail!("the lease of the stream expired before it could be renewed");
            }
            let attempt = async {
                if let Some(revision) = replace(&self.store, &self.key, &value, Some(written.revision)).await? {
                    return anyhow::Ok(Some(revision));
                }
                // Refused: another process has the lease, or an earlier write
                // of this one worked and its answer was lost.
                match entry(&self.store, &self.key).await? {
                    Some((revision, found)) if found.owner.as_ref() == Some(&self.owner) => {
                        written.revision = written.revision.max(revision);
                        Ok(None)
                    }
                    // This one was giving the lease back, and that worked.
                    Some((revision, found)) if value.owner.is_none() && found == value => Ok(Some(revision)),
                    // A copy that is behind may still show an old value.
                    Some((revision, _)) if revision <= written.revision => Ok(None),
                    _ => {
                        self.lost.cancel();
                        Ok(None)
                    }
                }
            };
            match timeout(left.min(ATTEMPT_TIMEOUT), attempt).await {
                Ok(Ok(Some(revision))) => {
                    *written = Written { value, revision, at };
                    return Ok(());
                }
                Ok(Ok(None)) => {}
                Ok(Err(error)) => {
                    tracing::warn!(key = self.key, error = %format!("{error:#}"), "Writing the lease failed; trying again")
                }
                Err(_) => tracing::warn!(key = self.key, "Writing the lease timed out; trying again"),
            }
            sleep(delay).await;
            delay = (delay * 2).min(MAX_RETRY_DELAY);
        }
    }
}

/// Writes the value again whenever it wasn't written for `pause`, until the
/// lease is lost.
async fn renew(shared: Arc<Shared>, pause: Duration) {
    loop {
        let next = shared.written.lock().await.at + pause;
        tokio::time::sleep_until(next).await;
        let mut written = shared.written.lock().await;
        if written.at + pause > Instant::now() {
            continue;
        }
        let value = written.value.clone();
        if let Err(error) = shared.write(&mut written, value).await {
            tracing::error!(key = shared.key, error = %format!("{error:#}"), "Lost the lease of the stream");
            return;
        }
    }
}

/// The current value and its revision.
async fn entry(store: &Store, key: &str) -> Result<Option<(u64, Value)>> {
    let entry = timeout(ATTEMPT_TIMEOUT, store.entry(key))
        .await
        .context("reading the lease timed out")?
        .context("reading the lease failed")?;
    let Some(Entry { value, revision, operation: Operation::Put, .. }) = entry else {
        return Ok(None);
    };
    let value = serde_json::from_slice(&value).context("the lease is unreadable")?;
    Ok(Some((revision, value)))
}

/// Writes the value if `revision` is still the current one, or if there is
/// none. Returns the new revision, or `None` if it was refused.
async fn replace(store: &Store, key: &str, value: &Value, revision: Option<u64>) -> Result<Option<u64>> {
    let value = serde_json::to_vec(value)?.into();
    match revision {
        Some(revision) => match store.update(key, value, revision).await {
            Ok(revision) => Ok(Some(revision)),
            Err(error) if error.kind() == UpdateErrorKind::WrongLastRevision => Ok(None),
            Err(error) => Err(error).context("writing the lease failed"),
        },
        None => match store.create(key, value).await {
            Ok(revision) => Ok(Some(revision)),
            Err(error) if error.kind() == CreateErrorKind::AlreadyExists => Ok(None),
            Err(error) => Err(error).context("writing the lease failed"),
        },
    }
}
