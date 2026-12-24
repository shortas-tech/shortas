//! Makes sure one process reads a stream at a time, and keeps its positions.
//!
//! Both are items of one DynamoDB table, with the key `reader`
//! (`<stream>/<consumer>`) and the sort key `item`: `lease`, or `shard#<id>`.
//! The lease has a counter that grows with every owner. Positions are only
//! written while the counter is the writer's own, so a process that stalled
//! and lost the lease can't move its successor's position.

use std::{
    collections::HashMap,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use anyhow::{anyhow, bail, Context, Result};
use aws_sdk_dynamodb::{
    operation::transact_write_items::TransactWriteItemsError,
    types::{AttributeValue, ConditionCheck, Put, TransactWriteItem},
    Client,
};
use tokio::time::{sleep, timeout, Instant};
use tokio_util::{sync::CancellationToken, task::AbortOnDropHandle};

use super::describe;

/// Most positions in one transaction, next to the check of the lease.
const MAX_POSITIONS: usize = 99;
const COMMIT_TIMEOUT: Duration = Duration::from_secs(10);
const RETRY_DELAY: Duration = Duration::from_millis(100);

#[derive(Debug, Clone, Copy)]
pub struct LeaseTimes {
    /// How long a lease lasts without being renewed.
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

/// How far a shard was handled.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Position {
    /// Sequence number of the last handled record.
    pub sequence: Option<String>,
    /// The shard is closed and every record of it was handled.
    pub done: bool,
}

/// The right to read a stream. Renewed in the background until dropped.
pub struct Lease {
    client: Client,
    table: String,
    reader: String,
    counter: u64,
    lost: CancellationToken,
    renewing: AbortOnDropHandle<()>,
}

fn text(value: impl Into<String>) -> AttributeValue {
    AttributeValue::S(value.into())
}

fn number(value: impl ToString) -> AttributeValue {
    AttributeValue::N(value.to_string())
}

fn read_number(item: &HashMap<String, AttributeValue>, name: &str) -> Result<u64> {
    item.get(name)
        .and_then(|v| v.as_n().ok())
        .and_then(|n| n.parse().ok())
        .with_context(|| format!("the lease has no {name}"))
}

fn now_millis() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis() as u64
}

fn expires(times: &LeaseTimes) -> AttributeValue {
    number(now_millis() + times.expiry.as_millis() as u64)
}

/// The lease as it was last seen.
struct Seen {
    counter: u64,
    expires: u64,
}

impl Lease {
    /// Waits until no other process has the lease, then takes it. `None` when
    /// `token` was cancelled first.
    pub async fn acquire(
        client: Client,
        table: &str,
        reader: &str,
        times: LeaseTimes,
        token: &CancellationToken,
    ) -> Result<Option<Self>> {
        let mut waiting = false;
        loop {
            // Not interrupted between taking the lease and knowing about it.
            if token.is_cancelled() {
                return Ok(None);
            }
            let started = Instant::now();
            if let Some(counter) = try_acquire(&client, table, reader, &times).await? {
                tracing::info!(reader, counter, "Took the lease of the stream");
                let lost = CancellationToken::new();
                let renewing = AbortOnDropHandle::new(tokio::spawn(renew(
                    client.clone(),
                    table.to_string(),
                    reader.to_string(),
                    counter,
                    times,
                    started,
                    lost.clone(),
                )));
                return Ok(Some(Self {
                    client,
                    table: table.to_string(),
                    reader: reader.to_string(),
                    counter,
                    lost,
                    renewing,
                }));
            }
            if !waiting {
                tracing::info!(reader, "Another process reads the stream; waiting for its lease");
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
        &self.lost
    }

    /// The positions of every shard handled so far, by shard ID.
    pub async fn positions(&self) -> Result<HashMap<String, Position>> {
        let mut positions = HashMap::new();
        let mut pages = self
            .client
            .query()
            .table_name(&self.table)
            .consistent_read(true)
            .key_condition_expression("#reader = :reader AND begins_with(#item, :shard)")
            .expression_attribute_names("#reader", "reader")
            .expression_attribute_names("#item", "item")
            .expression_attribute_values(":reader", text(&self.reader))
            .expression_attribute_values(":shard", text("shard#"))
            .into_paginator()
            .items()
            .send();
        while let Some(item) = pages.next().await {
            let item = item.map_err(describe).context("reading the stream positions failed")?;
            let shard = item
                .get("item")
                .and_then(|v| v.as_s().ok())
                .and_then(|s| s.strip_prefix("shard#"))
                .context("a position has no shard")?;
            let position = Position {
                sequence: item.get("sequence").and_then(|v| v.as_s().ok()).cloned(),
                done: item.get("done").and_then(|v| v.as_bool().ok()).copied().unwrap_or_default(),
            };
            positions.insert(shard.to_string(), position);
        }
        Ok(positions)
    }

    /// Stores positions, unless another process has the lease by now.
    pub async fn commit(&self, positions: &[(String, Position)]) -> Result<()> {
        for some in positions.chunks(MAX_POSITIONS) {
            timeout(COMMIT_TIMEOUT, self.commit_some(some))
                .await
                .context("committing the position timed out")??;
        }
        Ok(())
    }

    async fn commit_some(&self, positions: &[(String, Position)]) -> Result<()> {
        let check = ConditionCheck::builder()
            .table_name(&self.table)
            .key("reader", text(&self.reader))
            .key("item", text("lease"))
            .condition_expression("#counter = :counter")
            .expression_attribute_names("#counter", "counter")
            .expression_attribute_values(":counter", number(self.counter))
            .build()?;
        let mut items = vec![TransactWriteItem::builder().condition_check(check).build()];
        for (shard, position) in positions {
            let put = Put::builder()
                .table_name(&self.table)
                .item("reader", text(&self.reader))
                .item("item", text(format!("shard#{shard}")))
                .item("done", AttributeValue::Bool(position.done));
            let put = match &position.sequence {
                Some(sequence) => put.item("sequence", text(sequence)),
                None => put,
            };
            items.push(TransactWriteItem::builder().put(put.build()?).build());
        }
        loop {
            let result = self
                .client
                .transact_write_items()
                .set_transact_items(Some(items.clone()))
                .send()
                .await;
            let Err(error) = result else {
                return Ok(());
            };
            let reasons: Vec<&str> = match error.as_service_error() {
                Some(TransactWriteItemsError::TransactionCanceledException(cancelled)) => {
                    cancelled.cancellation_reasons().iter().filter_map(|r| r.code()).collect()
                }
                _ => vec![],
            };
            if reasons.contains(&"ConditionalCheckFailed") {
                self.lost.cancel();
                bail!("another process reads the stream now; the position was not committed");
            }
            // The lease was being renewed at the same moment.
            if reasons.contains(&"TransactionConflict") {
                sleep(RETRY_DELAY).await;
                continue;
            }
            return Err(describe(error).context("committing the position failed"));
        }
    }

    /// Lets another process take the lease at once.
    pub async fn release(self) {
        self.renewing.abort();
        let released = timeout(
            COMMIT_TIMEOUT,
            update(&self.client, &self.table, &self.reader, self.counter, number(0)),
        )
        .await
        .unwrap_or_else(|_| Err(anyhow!("timed out")));
        match released {
            Ok(true) => tracing::info!(reader = self.reader, "Released the lease of the stream"),
            Ok(false) => {}
            Err(error) => tracing::warn!(error = %format!("{error:#}"), "Releasing the lease failed; it will expire"),
        }
    }
}

/// Takes the lease if it is free, and returns its new counter.
async fn try_acquire(client: &Client, table: &str, reader: &str, times: &LeaseTimes) -> Result<Option<u64>> {
    let item = client
        .get_item()
        .table_name(table)
        .key("reader", text(reader))
        .key("item", text("lease"))
        .consistent_read(true)
        .send()
        .await
        .map_err(describe)
        .with_context(|| format!("reading the lease from {table} failed"))?
        .item;
    let seen = match &item {
        Some(item) => Some(Seen {
            counter: read_number(item, "counter")?,
            expires: read_number(item, "expires")?,
        }),
        None => None,
    };
    if seen.as_ref().is_some_and(|s| s.expires > now_millis()) {
        return Ok(None);
    }

    let counter = seen.as_ref().map_or(1, |s| s.counter + 1);
    let put = client
        .put_item()
        .table_name(table)
        .item("reader", text(reader))
        .item("item", text("lease"))
        .item("counter", number(counter))
        .item("expires", expires(times));
    let put = match seen {
        None => put
            .condition_expression("attribute_not_exists(#reader)")
            .expression_attribute_names("#reader", "reader"),
        // The expiry too, or an owner that renewed just now would lose it.
        Some(seen) => put
            .condition_expression("#counter = :counter AND #expires = :expires")
            .expression_attribute_names("#counter", "counter")
            .expression_attribute_names("#expires", "expires")
            .expression_attribute_values(":counter", number(seen.counter))
            .expression_attribute_values(":expires", number(seen.expires)),
    };
    match put.send().await {
        Ok(_) => Ok(Some(counter)),
        Err(error) if error.as_service_error().is_some_and(|error| error.is_conditional_check_failed_exception()) => Ok(None),
        Err(error) => Err(describe(error).context(format!("taking the lease in {table} failed"))),
    }
}

/// Sets the expiry of a lease that is still `counter`'s. `false` if it isn't.
async fn update(client: &Client, table: &str, reader: &str, counter: u64, expires: AttributeValue) -> Result<bool> {
    let result = client
        .update_item()
        .table_name(table)
        .key("reader", text(reader))
        .key("item", text("lease"))
        .update_expression("SET #expires = :expires")
        .condition_expression("#counter = :counter")
        .expression_attribute_names("#counter", "counter")
        .expression_attribute_names("#expires", "expires")
        .expression_attribute_values(":counter", number(counter))
        .expression_attribute_values(":expires", expires)
        .send()
        .await;
    match result {
        Ok(_) => Ok(true),
        Err(error) if error.as_service_error().is_some_and(|error| error.is_conditional_check_failed_exception()) => Ok(false),
        Err(error) => Err(describe(error)),
    }
}

/// Renews the lease until it is lost: to another process, or because it could
/// not be renewed before it expired.
async fn renew(
    client: Client,
    table: String,
    reader: String,
    counter: u64,
    times: LeaseTimes,
    mut renewed: Instant,
    lost: CancellationToken,
) {
    let mut pause = times.renew;
    loop {
        sleep(pause).await;
        let started = Instant::now();
        let left = (renewed + times.expiry).saturating_duration_since(started);
        if left.is_zero() {
            tracing::error!(reader, "The lease of the stream expired before it could be renewed");
            break;
        }
        match timeout(left, update(&client, &table, &reader, counter, expires(&times))).await {
            Ok(Ok(true)) => {
                renewed = started;
                pause = times.renew;
            }
            Ok(Ok(false)) => {
                tracing::error!(reader, "Another process took the lease of the stream");
                break;
            }
            Ok(Err(error)) => {
                tracing::warn!(reader, error = %format!("{error:#}"), "Renewing the lease failed; trying again");
                pause = times.renew / 10;
            }
            Err(_) => pause = Duration::ZERO,
        }
    }
    lost.cancel();
}
