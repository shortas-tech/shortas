//! Reads a stream in batches and commits a batch's position only after it was
//! handled, so a record is never committed before it was stored or passed on.

use std::time::Duration;

use anyhow::{anyhow, Result};
use prometheus::{Gauge, IntCounter, IntGauge, Opts};
use tokio::time::{timeout_at, Instant};
use tokio_util::sync::CancellationToken;

use crate::{
    fluvio::FluvioSource,
    kinesis::source::KinesisSource,
    nats::source::NatsSource,
    settings::StreamConfig,
};

const RECONNECT_DELAY: Duration = Duration::from_secs(3);

/// Where to read and how much at a time.
#[derive(Debug, Clone)]
pub struct ReaderConfig {
    pub stream: StreamConfig,
    /// Most records in a batch.
    pub max_batch: usize,
    /// Longest a batch waits for more records after its first.
    pub batch_time: Duration,
}

/// A record and its position in the stream, which only the stream can read.
#[derive(Debug, Clone, PartialEq)]
pub struct Record {
    pub position: String,
    pub value: Vec<u8>,
}

/// Counters of a reader, named after its service.
#[derive(Clone)]
pub struct Counters {
    /// Records the stream skipped, which were read again.
    pub skipped: IntCounter,
    /// Records a handler could not read. Handlers count these.
    pub unreadable: IntCounter,
    /// Reads that failed and were started again.
    pub errors: IntCounter,
    /// Whether this process is the one reading the stream.
    pub active: IntGauge,
    /// Age of the oldest record not handled yet. Fluvio doesn't tell.
    pub lag: Gauge,
    /// Records the stream deleted before they were read. Only NATS tells.
    pub deleted: IntCounter,
}

impl Counters {
    /// Registers `{prefix}_stream_skipped_total`, `{prefix}_unreadable_total`,
    /// `{prefix}_stream_errors_total`, `{prefix}_stream_active` and, for a
    /// stream that tells them, `{prefix}_stream_lag_seconds` and
    /// `{prefix}_stream_deleted_total`. Once per process.
    pub fn register(prefix: &str, stream: &StreamConfig) -> Result<Self> {
        let counters = Self::unregistered(prefix)?;
        for counter in [&counters.skipped, &counters.unreadable, &counters.errors] {
            prometheus::register(Box::new(counter.clone()))?;
        }
        prometheus::register(Box::new(counters.active.clone()))?;
        if !matches!(stream, StreamConfig::Fluvio(_)) {
            prometheus::register(Box::new(counters.lag.clone()))?;
        }
        if matches!(stream, StreamConfig::Nats(_)) {
            prometheus::register(Box::new(counters.deleted.clone()))?;
        }
        Ok(counters)
    }

    pub fn unregistered(prefix: &str) -> Result<Self> {
        let counter = |name: &str, help: &str| IntCounter::with_opts(Opts::new(format!("{prefix}_{name}"), help));
        Ok(Self {
            skipped: counter("stream_skipped_total", "Records the stream skipped, which were read again")?,
            unreadable: counter("unreadable_total", "Records that could not be read, which were skipped")?,
            errors: counter("stream_errors_total", "Reads of the stream that failed and were started again")?,
            deleted: counter("stream_deleted_total", "Records the stream deleted before they were read, which are lost")?,
            active: IntGauge::new(
                format!("{prefix}_stream_active"),
                "1 while this process is the one reading the stream",
            )?,
            lag: Gauge::new(
                format!("{prefix}_stream_lag_seconds"),
                "Age of the oldest record of the stream that is not handled yet",
            )?,
        })
    }
}

/// Handles a batch. Returning an error leaves the batch uncommitted: it is
/// read again after reconnecting.
#[async_trait::async_trait]
pub trait Handler: Send {
    async fn handle(&mut self, records: &[Record]) -> Result<()>;
}

/// A stream with a position. The reader is written against this, so its
/// batching and commits can be tested without one. Dropping the future of
/// `next` loses no record.
#[async_trait::async_trait]
pub trait Source: Send {
    /// The next record, `None` when the stream ended.
    async fn next(&mut self) -> Option<Result<Record>>;
    /// Commits the position after the last record `next` returned.
    async fn commit(&mut self) -> Result<()>;
}

/// Reads and handles batches until `token` is cancelled, reconnecting after
/// errors. The batch being handled is finished and committed first. Except on
/// Fluvio, waits while another process is reading the stream.
pub async fn run<H: Handler>(
    config: &ReaderConfig,
    handler: &mut H,
    counters: &Counters,
    token: &CancellationToken,
) {
    while !token.is_cancelled() {
        let result = connect_and_read(config, handler, counters, token).await;
        counters.active.set(0);
        counters.lag.set(0.0);
        match result {
            Ok(()) => return,
            Err(e) => {
                counters.errors.inc();
                tracing::error!(stream = config.stream.name(), error = %format!("{e:#}"), "Reading the stream failed; reconnecting");
            }
        }
        tokio::select! {
            _ = token.cancelled() => return,
            _ = tokio::time::sleep(RECONNECT_DELAY) => {}
        }
    }
}

async fn connect_and_read<H: Handler>(
    config: &ReaderConfig,
    handler: &mut H,
    counters: &Counters,
    token: &CancellationToken,
) -> Result<()> {
    match &config.stream {
        StreamConfig::Fluvio(stream) => {
            let mut source = tokio::select! {
                _ = token.cancelled() => return Ok(()),
                source = FluvioSource::connect(stream, counters.skipped.clone()) => source?,
            };
            counters.active.set(1);
            read(&mut source, config, handler, token).await
        }
        StreamConfig::Nats(stream) => {
            let Some(mut source) = NatsSource::connect(stream, counters, token).await? else {
                return Ok(());
            };
            counters.active.set(1);
            let result = read(&mut source, config, handler, token).await;
            source.close().await;
            result
        }
        StreamConfig::Kinesis(stream) => {
            let Some(mut source) = KinesisSource::connect(stream, counters.lag.clone(), token).await? else {
                return Ok(());
            };
            counters.active.set(1);
            let result = read(&mut source, config, handler, token).await;
            source.close().await;
            result
        }
    }
}

/// Handles batches from `source` until `token` is cancelled or something
/// fails. Each batch is committed once handled.
pub async fn read<S: Source, H: Handler>(
    source: &mut S,
    config: &ReaderConfig,
    handler: &mut H,
    token: &CancellationToken,
) -> Result<()> {
    loop {
        let first = tokio::select! {
            biased;
            _ = token.cancelled() => return Ok(()),
            first = source.next() => first,
        };
        let first = first.ok_or_else(|| anyhow!("the stream ended"))??;
        let mut batch = vec![first];

        let deadline = Instant::now() + config.batch_time;
        while batch.len() < config.max_batch {
            let next = tokio::select! {
                biased;
                _ = token.cancelled() => break,
                next = timeout_at(deadline, source.next()) => next,
            };
            match next {
                Ok(Some(record)) => batch.push(record?),
                // An ended stream is noticed on the next read.
                Ok(None) | Err(_) => break,
            }
        }

        handler.handle(&batch).await?;
        source.commit().await?;
    }
}

#[cfg(test)]
mod tests {
    use std::collections::VecDeque;

    use super::*;
    use crate::settings::FluvioStream;
    use anyhow::bail;

    /// Yields records at `offsets`, then waits forever.
    struct Fake {
        stream: VecDeque<i64>,
        last: Option<i64>,
        committed: Vec<i64>,
    }

    impl Fake {
        fn new(offsets: impl IntoIterator<Item = i64>) -> Self {
            Self { stream: offsets.into_iter().collect(), last: None, committed: vec![] }
        }
    }

    fn at(offset: i64) -> Record {
        Record { position: offset.to_string(), value: vec![] }
    }

    #[async_trait::async_trait]
    impl Source for Fake {
        async fn next(&mut self) -> Option<Result<Record>> {
            match self.stream.pop_front() {
                Some(offset) => {
                    self.last = Some(offset);
                    Some(Ok(at(offset)))
                }
                None => futures::future::pending().await,
            }
        }
        async fn commit(&mut self) -> Result<()> {
            self.committed.extend(self.last);
            Ok(())
        }
    }

    /// Records batches; fails the batch numbered `fail_at`, and cancels
    /// `token` after `stop_after` batches.
    struct Collect {
        batches: Vec<Vec<i64>>,
        fail_at: Option<usize>,
        stop_after: usize,
        token: CancellationToken,
    }

    #[async_trait::async_trait]
    impl Handler for Collect {
        async fn handle(&mut self, records: &[Record]) -> Result<()> {
            if self.fail_at == Some(self.batches.len()) {
                bail!("store unavailable");
            }
            self.batches.push(records.iter().map(|r| r.position.parse().unwrap()).collect());
            if self.batches.len() == self.stop_after {
                self.token.cancel();
            }
            Ok(())
        }
    }

    fn config(max_batch: usize) -> ReaderConfig {
        ReaderConfig {
            stream: StreamConfig::Fluvio(FluvioStream {
                host: String::new(),
                topic: "t".into(),
                consumer: "c".into(),
            }),
            max_batch,
            batch_time: Duration::from_millis(20),
        }
    }

    fn collect(token: &CancellationToken, stop_after: usize) -> Collect {
        Collect { batches: vec![], fail_at: None, stop_after, token: token.clone() }
    }

    #[tokio::test]
    async fn commits_each_batch_after_handling_it() {
        let token = CancellationToken::new();
        let mut source = Fake::new(0..7);
        let mut handler = collect(&token, 3);
        read(&mut source, &config(3), &mut handler, &token).await.unwrap();
        assert_eq!(handler.batches, [vec![0, 1, 2], vec![3, 4, 5], vec![6]]);
        assert_eq!(source.committed, [2, 5, 6]);
    }

    #[tokio::test]
    async fn a_failed_batch_is_not_committed() {
        let token = CancellationToken::new();
        let mut source = Fake::new(0..6);
        let mut handler = Collect { fail_at: Some(1), ..collect(&token, 9) };
        let error = read(&mut source, &config(3), &mut handler, &token).await.unwrap_err();
        assert_eq!(error.to_string(), "store unavailable");
        assert_eq!(source.committed, [2]);
    }

    #[tokio::test]
    async fn cancelling_finishes_and_commits_the_batch() {
        let token = CancellationToken::new();
        let mut source = Fake::new(0..2);
        let mut handler = collect(&token, 9);
        let stop = token.clone();
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_millis(5)).await;
            stop.cancel();
        });
        let mut long = config(100);
        long.batch_time = Duration::from_secs(60);
        read(&mut source, &long, &mut handler, &token).await.unwrap();
        assert_eq!(handler.batches, [vec![0, 1]]);
        assert_eq!(source.committed, [1]);
    }
}
