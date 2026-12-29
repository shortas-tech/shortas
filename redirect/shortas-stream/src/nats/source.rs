//! Reads a NATS stream in order, one process at a time.

use std::{
    sync::{Arc, Mutex, OnceLock},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use anyhow::{anyhow, bail, Context as _, Result};
use async_nats::jetstream::{
    consumer::{
        pull::{Ordered, OrderedConfig},
        DeliverPolicy,
    },
    stream::Stream,
};
use futures::StreamExt;
use prometheus::{Gauge, IntCounter};
use tokio::time::{interval_at, sleep, timeout, Instant, Interval};
use tokio_util::{sync::CancellationToken, task::AbortOnDropHandle};

use crate::{
    reader::{Counters, Record, Source},
    settings::NatsStream,
};

use super::lease::{Lease, LeaseTimes, Position};

const CONNECT_TIMEOUT: Duration = Duration::from_secs(15);
const LAG_INTERVAL: Duration = Duration::from_secs(1);
/// How often to check that the stream is still the same one.
const CHECK_INTERVAL: Duration = Duration::from_secs(30);

/// When the oldest record that isn't handled yet arrived in the stream, in
/// milliseconds.
type Oldest = Arc<Mutex<Option<i64>>>;

pub struct NatsSource {
    name: String,
    stream: Stream,
    /// When the stream was created.
    created: String,
    lease: Lease,
    messages: Ordered,
    /// Sequence number of the last record returned. `None` before the first
    /// one of a stream that was never read.
    last: Option<u64>,
    committed: Option<u64>,
    /// When the last record arrived, and whether more were waiting behind it.
    last_arrival: (i64, bool),
    oldest: Oldest,
    check: Interval,
    deleted: IntCounter,
    _lag: AbortOnDropHandle<()>,
}

/// Names this process in leases.
fn process() -> &'static str {
    static PROCESS: OnceLock<String> = OnceLock::new();
    PROCESS.get_or_init(|| uuid::Uuid::new_v4().to_string())
}

fn created(stream: &async_nats::jetstream::stream::Info) -> String {
    stream.created.unix_timestamp_nanos().to_string()
}

impl NatsSource {
    /// Waits for the lease of the stream, then continues after the committed
    /// position, or at the oldest record. `None` when `token` was cancelled
    /// while waiting.
    pub async fn connect(stream: &NatsStream, counters: &Counters, token: &CancellationToken) -> Result<Option<Self>> {
        Self::connect_as(process(), stream, LeaseTimes::default(), CHECK_INTERVAL, counters, token).await
    }

    pub(crate) async fn connect_as(
        owner: &str,
        config: &NatsStream,
        times: LeaseTimes,
        check: Duration,
        counters: &Counters,
        token: &CancellationToken,
    ) -> Result<Option<Self>> {
        let nats = &config.servers;
        let open = async {
            let client = super::options(nats).connect(super::servers(nats)?).await.context("connecting to NATS failed")?;
            let context = super::jetstream(client);
            let stream = super::stream(&context, nats, &config.stream).await?;
            let store = super::positions(&context, nats).await?;
            anyhow::Ok((stream, store))
        };
        let (stream, store) = tokio::select! {
            _ = token.cancelled() => return Ok(None),
            opened = timeout(CONNECT_TIMEOUT, open) => opened.context("connecting to NATS timed out")??,
        };
        let key = format!("{}.{}", config.stream, config.consumer);
        let Some(lease) = Lease::acquire(store, &key, owner, times, token).await? else {
            return Ok(None);
        };
        match timeout(CONNECT_TIMEOUT, start(&stream, &config.stream, &lease)).await {
            Ok(Ok((created, last, messages))) => {
                let oldest = Oldest::default();
                Ok(Some(Self {
                    name: config.stream.clone(),
                    stream,
                    created,
                    lease,
                    messages,
                    last,
                    committed: last,
                    last_arrival: (0, false),
                    _lag: AbortOnDropHandle::new(tokio::spawn(measure_lag(oldest.clone(), counters.lag.clone()))),
                    oldest,
                    check: interval_at(Instant::now() + check, check),
                    deleted: counters.deleted.clone(),
                }))
            }
            failed => {
                lease.release().await;
                Err(match failed {
                    Ok(Err(error)) => error,
                    _ => anyhow!("starting to read {} timed out", config.stream),
                })
            }
        }
    }

    /// Stops reading and lets another process continue.
    pub async fn close(self) {
        drop(self.messages);
        self.lease.release().await;
    }

    /// Fails if the stream was created again, or lost records that were read:
    /// the reader would wait for a number that comes much later.
    async fn check(&mut self) -> Result<()> {
        // While the servers choose a leader there is no answer.
        let Ok(info) = self.stream.get_info().await else {
            return Ok(());
        };
        if created(&info) != self.created {
            bail!("the stream was created again");
        }
        if self.last.is_some_and(|last| info.state.last_sequence < last) {
            bail!("the stream lost records at its end");
        }
        Ok(())
    }

    async fn next_record(&mut self) -> Result<Record> {
        loop {
            let message = tokio::select! {
                biased;
                _ = self.lease.lost().cancelled() => bail!("the lease of the stream was lost"),
                _ = self.check.tick() => None,
                message = self.messages.next() => Some(message),
            };
            let Some(message) = message else {
                self.check().await?;
                continue;
            };
            let message = message.context("the stream ended")?.context("reading the stream failed")?;
            let info = message.info().map_err(|error| anyhow!("a record has no position: {error}"))?;
            let sequence = info.stream_sequence;
            match self.last {
                Some(last) if sequence <= last => continue,
                Some(last) if sequence > last + 1 => {
                    let count = sequence - last - 1;
                    self.deleted.inc_by(count);
                    tracing::error!(stream = self.name, count, "The stream deleted records before they were read");
                }
                _ => {}
            }
            let arrived = (info.published.unix_timestamp_nanos() / 1_000_000) as i64;
            self.last_arrival = (arrived, info.pending > 0);
            if self.last == self.committed {
                *self.oldest.lock().unwrap() = Some(arrived);
            }
            self.last = Some(sequence);
            return Ok(Record { position: sequence.to_string(), value: message.payload.to_vec() });
        }
    }
}

#[async_trait::async_trait]
impl Source for NatsSource {
    async fn next(&mut self) -> Option<Result<Record>> {
        Some(self.next_record().await)
    }

    async fn commit(&mut self) -> Result<()> {
        let Some(sequence) = self.last else {
            return Ok(());
        };
        self.lease.commit(Position { stream: self.created.clone(), sequence }).await?;
        self.committed = Some(sequence);
        // The next one arrived after this one. How long after isn't known yet.
        let (arrived, more) = self.last_arrival;
        *self.oldest.lock().unwrap() = more.then_some(arrived);
        Ok(())
    }
}

/// Starts reading after the committed position. Returns when the stream was
/// created and the number of the last handled record.
async fn start(stream: &Stream, name: &str, lease: &Lease) -> Result<(String, Option<u64>, Ordered)> {
    // Asked again: waiting for the lease may have taken long.
    let info = stream.get_info().await.context("reading the state of the stream failed")?;
    let created = created(&info);
    let last = match lease.position().await {
        Some(position) if position.stream != created => {
            tracing::warn!(stream = name, "The stream was created again; reading it from its beginning");
            None
        }
        Some(position) if position.sequence > info.state.last_sequence => {
            let end = info.state.last_sequence;
            tracing::error!(stream = name, position = position.sequence, end, "The stream lost records at its end");
            Some(end)
        }
        position => position.map(|p| p.sequence),
    };
    let deliver_policy = match last {
        Some(last) => DeliverPolicy::ByStartSequence { start_sequence: last + 1 },
        None => DeliverPolicy::All,
    };
    let messages = stream
        .create_consumer(OrderedConfig { deliver_policy, ..Default::default() })
        .await
        .context("creating a consumer failed")?
        .messages()
        .await
        .context("reading the stream failed")?;
    Ok((created, last, messages))
}

async fn measure_lag(oldest: Oldest, lag: Gauge) {
    loop {
        let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis() as i64;
        let millis = oldest.lock().unwrap().map_or(0, |arrived| (now - arrived).max(0));
        lag.set(millis as f64 / 1000.0);
        sleep(LAG_INTERVAL).await;
    }
}
