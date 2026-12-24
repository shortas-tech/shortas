//! Stores each batch of clicks read from the stream.

use std::time::Duration;

use anyhow::{bail, Result};
use chrono::Utc;
use lazy_static::lazy_static;
use prometheus::{register_int_counter, IntCounter};
use shortas_stream::{Counters, Handler, Record};
use tokio_util::sync::CancellationToken;

use crate::{
    adapters::clickhouse::{row, ClickhouseClickStreamStore},
    core::{
        metrics::{Timer, METRICS},
        ClickStreamItem,
    },
};

const RETRY_DELAY: Duration = Duration::from_secs(1);
const MAX_RETRY_DELAY: Duration = Duration::from_secs(30);

lazy_static! {
    pub static ref INSERT_RETRIES: IntCounter = register_int_counter!(
        "aggregator_insert_retries_total",
        "Inserts of a batch of clicks that failed and were tried again"
    )
    .unwrap();
}

pub struct Storer {
    pub store: ClickhouseClickStreamStore,
    pub counters: Counters,
    pub token: CancellationToken,
}

#[async_trait::async_trait]
impl Handler for Storer {
    /// Stores the batch, trying again until it is stored. Stopping meanwhile
    /// returns an error, so the batch is not committed and is read again.
    async fn handle(&mut self, records: &[Record]) -> Result<()> {
        let clicks = self.read(records);
        let traced: Vec<ClickStreamItem> = clicks.iter().filter(|c| c.trace.is_some()).cloned().collect();
        let readable = clicks.len();
        let rows: Vec<_> = clicks.into_iter().filter_map(row).collect();
        // Clicks missing required fields; unreadable records were counted
        // while reading.
        self.counters.unreadable.inc_by((readable - rows.len()) as u64);

        let timer = Timer::new();
        let mut delay = RETRY_DELAY;
        while let Err(e) = self.store.insert(&rows).await {
            if self.token.is_cancelled() {
                bail!("stopped before {} clicks were stored: {e:#}", rows.len());
            }
            INSERT_RETRIES.inc();
            tracing::error!(error = %format!("{e:#}"), rows = rows.len(), "Storing clicks failed; trying again");
            tokio::select! {
                _ = self.token.cancelled() => {}
                _ = tokio::time::sleep(delay) => {}
            }
            delay = (delay * 2).min(MAX_RETRY_DELAY);
        }
        trace_stored(&traced, &timer);
        Ok(())
    }
}

impl Storer {
    /// The clicks of `records`. Unreadable records and clicks missing
    /// required fields are counted and skipped.
    fn read(&self, records: &[Record]) -> Vec<ClickStreamItem> {
        let mut clicks = Vec::with_capacity(records.len());
        for record in records {
            match serde_json::from_slice::<ClickStreamItem>(&record.value) {
                Ok(click) => {
                    METRICS.clicks_processed_total.inc();
                    trace_read(&click);
                    clicks.push(click);
                }
                Err(e) => {
                    self.counters.unreadable.inc();
                    tracing::error!(position = record.position, error = %e, "Skipping an unreadable click");
                }
            }
        }
        clicks
    }
}

/// Debug-route metrics and logs when a click is read.
fn trace_read(click: &ClickStreamItem) {
    let Some(trace) = &click.trace else {
        return;
    };
    METRICS.debug_clicks_total.inc();
    if let Some(router_exit_utc) = trace.router_exit_utc {
        let latency = Utc::now().signed_duration_since(router_exit_utc).num_milliseconds() as f64 / 1000.0;
        METRICS.debug_queue_latency.observe(latency.max(0.0));
    }
    tracing::warn!(
        trace_id = %trace.trace_id,
        route_id = %click.route_id,
        service = "click-aggregator",
        step = "InitModule",
        "Debug trace: init module executed"
    );
}

/// Debug-route metrics and logs once their batch is stored.
fn trace_stored(traced: &[ClickStreamItem], timer: &Timer) {
    for click in traced {
        let Some(trace) = &click.trace else {
            continue;
        };
        timer.observe_duration_seconds(&METRICS.debug_store_duration);
        let queue_latency_ms = trace
            .router_exit_utc
            .map(|exit| Utc::now().signed_duration_since(exit).num_milliseconds() as f64)
            .unwrap_or(0.0);
        if let Ok(click_json) = serde_json::to_string(click) {
            tracing::warn!(
                trace_id = %trace.trace_id,
                route_id = %click.route_id,
                service = "click-aggregator",
                step = "StoreModule",
                router_total_ms = %trace.total_ms,
                queue_latency_ms = %queue_latency_ms,
                store_duration_ms = %(timer.elapsed_seconds() * 1000.0),
                click = %click_json,
                "Debug trace: click stored to ClickHouse"
            );
        }
    }
}
