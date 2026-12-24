//! A Fluvio topic as a [`Source`].

use std::{collections::VecDeque, ops::Range, time::Duration};

use anyhow::{anyhow, bail, Context, Result};
use fluvio::{
    consumer::{ConsumerConfigExtBuilder, ConsumerStream, OffsetManagementStrategy, Record as FluvioRecord},
    Fluvio, FluvioClusterConfig, Offset,
};
use futures::StreamExt;
use prometheus::IntCounter;
use tokio::time::timeout;

use crate::{
    reader::{Record, Source},
    sequence::Sequence,
    settings::FluvioStream,
};

const COMMIT_TIMEOUT: Duration = Duration::from_secs(10);
const REREAD_TIMEOUT: Duration = Duration::from_secs(10);

/// A partition of a Fluvio topic, read under a consumer name.
///
/// A position committed through a stream whose `next` was ever cancelled is
/// never flushed: flushing waits forever. Batches end by timing out a `next`,
/// so positions are committed through a short-lived stream instead, which
/// reads only the last handled record and commits it (about 10 ms).
pub struct FluvioSource {
    fluvio: Fluvio,
    topic: String,
    consumer: String,
    /// Offset of the last record `next` returned.
    last: Option<i64>,
    sequence: Sequence,
    /// Records skipped before `ready`, to be read again.
    gap: Range<i64>,
    /// Records read and not returned yet.
    ready: VecDeque<(i64, Record)>,
    skipped: IntCounter,
    stream: std::pin::Pin<Box<dyn ConsumerStream<Item = std::result::Result<FluvioRecord, fluvio::dataplane::link::ErrorCode>> + Send>>,
}

impl FluvioSource {
    /// Starts after the consumer's committed position, or at the beginning.
    pub async fn connect(config: &FluvioStream, skipped: IntCounter) -> Result<Self> {
        let fluvio = Fluvio::connect_with_config(&FluvioClusterConfig::new(config.host.clone()))
            .await
            .context("connecting failed")?;
        let consumer = ConsumerConfigExtBuilder::default()
            .topic(config.topic.clone())
            .offset_consumer(config.consumer.clone())
            .offset_start(Offset::beginning())
            .offset_strategy(OffsetManagementStrategy::Manual)
            .build()?;
        let stream = fluvio.consumer_with_config(consumer).await?;
        Ok(Self {
            fluvio,
            topic: config.topic.clone(),
            consumer: config.consumer.clone(),
            last: None,
            sequence: Sequence::default(),
            gap: 0..0,
            ready: VecDeque::new(),
            skipped,
            stream: Box::pin(stream),
        })
    }

    /// Reads the records at `offsets`, without changing the position.
    async fn reread(&mut self, offsets: Range<i64>) -> Result<Vec<(i64, Record)>> {
        let config = ConsumerConfigExtBuilder::default()
            .topic(self.topic.clone())
            .offset_start(Offset::absolute(offsets.start)?)
            .build()?;
        let mut stream = self.fluvio.consumer_with_config(config).await?;
        let mut records = Vec::new();
        for _ in offsets.clone() {
            let found = timeout(REREAD_TIMEOUT, stream.next())
                .await
                .context("reading skipped records timed out")?
                .context("the stream ended while reading skipped records")?
                .map_err(|error| anyhow!("{error}"))?;
            records.push(record(found));
        }
        let found: Vec<i64> = records.iter().map(|(offset, _)| *offset).collect();
        if found != offsets.clone().collect::<Vec<_>>() {
            bail!("reading skipped records {offsets:?} returned offsets {found:?}");
        }
        Ok(records)
    }
}

fn record(r: FluvioRecord) -> (i64, Record) {
    let record = Record {
        position: r.offset().to_string(),
        value: r.value().to_vec(),
    };
    (r.offset(), record)
}

#[async_trait::async_trait]
impl Source for FluvioSource {
    async fn next(&mut self) -> Option<Result<Record>> {
        // A dropped `next` leaves `gap` and `ready` as they are, so what was
        // skipped is read by the next one.
        if self.ready.is_empty() {
            match self.stream.next().await? {
                Ok(read) => {
                    let (offset, record) = record(read);
                    self.gap = self.sequence.read(offset);
                    self.ready.push_back((offset, record));
                }
                Err(error) => return Some(Err(anyhow!("{error}"))),
            }
        }
        if !self.gap.is_empty() {
            tracing::warn!(skipped = ?self.gap, "The stream skipped records; reading them again");
            let found = match self.reread(self.gap.clone()).await {
                Ok(found) => found,
                Err(error) => return Some(Err(error)),
            };
            self.skipped.inc_by(found.len() as u64);
            self.gap = 0..0;
            for read in found.into_iter().rev() {
                self.ready.push_front(read);
            }
        }
        let (offset, record) = self.ready.pop_front()?;
        self.last = Some(offset);
        Some(Ok(record))
    }

    async fn commit(&mut self) -> Result<()> {
        let Some(last) = self.last else {
            return Ok(());
        };
        let config = ConsumerConfigExtBuilder::default()
            .topic(self.topic.clone())
            .offset_consumer(self.consumer.clone())
            .offset_start(Offset::absolute(last)?)
            .offset_strategy(OffsetManagementStrategy::Manual)
            .build()?;
        let fluvio = &self.fluvio;
        timeout(COMMIT_TIMEOUT, async {
            let mut stream = fluvio.consumer_with_config(config).await?;
            let found = stream
                .next()
                .await
                .context("the stream ended while committing")?
                .map_err(|error| anyhow!("{error}"))?;
            if found.offset() != last {
                bail!("committing {last} read offset {}", found.offset());
            }
            stream.offset_commit().await.map_err(|error| anyhow!("{error}"))?;
            stream.offset_flush().await.map_err(|error| anyhow!("{error}"))
        })
        .await
        .context("committing the position timed out")?
        .context("committing the position failed")
    }
}

/// Needs a Fluvio whose SPU can be reached by the address it advertises. For
/// the local stack that is inside its network, with `FLUVIO_HOST=sc:9003`.
#[cfg(test)]
mod tests {
    use std::time::Instant;

    use fluvio::{metadata::topic::TopicSpec, RecordKey, TopicProducerConfigBuilder};

    use super::*;

    const RECORDS: usize = 20_000;

    #[tokio::test]
    #[ignore = "needs Fluvio"]
    async fn a_large_backlog_is_read_without_a_gap() {
        let host = std::env::var("FLUVIO_HOST").unwrap_or_else(|_| "sc:9003".into());
        let topic = format!("test-backlog-{}", uuid::Uuid::new_v4().simple());
        let fluvio = Fluvio::connect_with_config(&FluvioClusterConfig::new(host.clone())).await.unwrap();
        let admin = fluvio.admin().await;
        admin.create(topic.clone(), false, TopicSpec::new_computed(1, 1, None)).await.unwrap();

        let result = tokio::spawn(read_backlog(fluvio, host, topic.clone())).await;
        admin.delete::<TopicSpec>(topic).await.unwrap();
        result.unwrap();
    }

    async fn read_backlog(fluvio: Fluvio, host: String, topic: String) {
        let config = TopicProducerConfigBuilder::default().linger(Duration::from_millis(5)).build().unwrap();
        let mut producer = None;
        let started = Instant::now();
        // The topic takes a moment to get its partition.
        while producer.is_none() && started.elapsed() < Duration::from_secs(20) {
            producer = fluvio.topic_producer_with_config(&topic, config.clone()).await.ok();
            tokio::time::sleep(Duration::from_millis(200)).await;
        }
        let producer = producer.expect("the topic has no partition");
        let padding = "x".repeat(400);
        for i in 0..RECORDS {
            producer.send(RecordKey::NULL, format!("{i}:{padding}")).await.unwrap();
        }
        producer.flush().await.unwrap();

        let stream = FluvioStream { host, topic, consumer: "test".into() };
        let skipped = IntCounter::new("skipped", "s").unwrap();
        let mut read = 0;
        // In two parts, the second from the committed position.
        for end in [RECORDS / 2, RECORDS] {
            let mut source = FluvioSource::connect(&stream, skipped.clone()).await.unwrap();
            while read < end {
                // As the reader does: a wait that is often dropped, as at the
                // end of a batch, then one for the first record of the next.
                let next = match timeout(Duration::from_millis(1), source.next()).await {
                    Ok(next) => next,
                    Err(_) => timeout(Duration::from_secs(20), source.next())
                        .await
                        .unwrap_or_else(|_| panic!("stuck at {read}")),
                };
                let record = next.unwrap().unwrap();
                assert_eq!(record.position, read.to_string());
                assert!(record.value.starts_with(format!("{read}:").as_bytes()));
                read += 1;
            }
            source.commit().await.unwrap();
        }
        println!("read {read} records, {} of them again", skipped.get());
    }
}
