//! Stores conversion records from the stream, in batches. A batch's position
//! is committed only after it is stored, so a record is never lost; one may
//! be stored again after a crash, which changes nothing.

use std::time::Duration;

use anyhow::Result;
use chrono::Utc;
use shortas_stream::{Counters, Handler, ReaderConfig, Record, StreamConfig};

use super::{
    record::ConversionRecord,
    store::{Batch, ConversionStore},
    RECORDS,
};

const MAX_BATCH: usize = 1_000;
const BATCH_TIME: Duration = Duration::from_millis(500);

pub fn reader_config(stream: StreamConfig) -> ReaderConfig {
    ReaderConfig {
        stream,
        max_batch: MAX_BATCH,
        batch_time: BATCH_TIME,
    }
}

/// Stores each batch, deciding events whose click is already stored.
pub struct Storer {
    pub store: ConversionStore,
    pub counters: Counters,
}

#[async_trait::async_trait]
impl Handler for Storer {
    async fn handle(&mut self, records: &[Record]) -> Result<()> {
        let unreadable = store_batch(&self.store, records.iter().map(|r| r.value.as_slice())).await?;
        self.counters.unreadable.inc_by(unreadable);
        Ok(())
    }
}

/// Stores records, deciding events whose click is already stored.
/// Returns how many records were unreadable.
pub async fn store_batch<'a>(
    store: &ConversionStore,
    payloads: impl Iterator<Item = &'a [u8]>,
) -> Result<u64> {
    let records: Vec<Result<ConversionRecord>> = payloads
        .map(|payload| serde_json::from_slice(payload).map_err(anyhow::Error::from))
        .collect();
    let mut ids: Vec<&str> = records
        .iter()
        .flatten()
        .filter(|r| r.rejection.is_none() && !r.is_refund())
        .filter_map(|r| r.click_id.as_deref())
        .collect();
    ids.sort_unstable();
    ids.dedup();
    let clicks = store.clicks(&ids).await?;

    let now = Utc::now();
    let mut batch = Batch::default();
    let mut outcomes = Vec::new();
    for record in &records {
        let outcome = match record {
            Ok(record) => batch.add(record, &clicks, now),
            Err(error) => Err(anyhow::anyhow!("{error}")),
        };
        // Skipped, or it would block every later record.
        outcomes.push(outcome.unwrap_or_else(|e| {
            tracing::error!(error = %e, "Skipping an unreadable conversion record");
            "unreadable"
        }));
    }
    store.insert(batch).await?;
    let unreadable = outcomes.iter().filter(|&&o| o == "unreadable").count() as u64;
    for outcome in outcomes {
        RECORDS.with_label_values(&[outcome]).inc();
    }
    Ok(unreadable)
}
