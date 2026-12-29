//! Publishes records to a Kinesis stream in batches, from one background
//! task. A record is sent again until Kinesis confirms it, so one whose
//! confirmation was lost may be stored twice.

use std::{
    collections::VecDeque,
    sync::{Arc, Mutex},
    time::Duration,
};

use anyhow::{anyhow, bail, Context, Result};
use aws_sdk_kinesis::{
    config::{retry::RetryConfig, timeout::TimeoutConfig},
    primitives::Blob,
    types::PutRecordsRequestEntry,
    Client,
};
use prometheus::IntCounter;
use sha2::{Digest, Sha256};
use tokio::{
    sync::{mpsc, oneshot},
    time::{sleep, timeout, timeout_at, Instant},
};
use tokio_util::{
    sync::CancellationToken,
    task::{task_tracker::TaskTrackerToken, TaskTracker},
};

use super::describe;

/// Limits of one `PutRecords` call. AWS allows 5 MB, keys included.
const MAX_RECORDS: usize = 500;
const MAX_BYTES: usize = 4_000_000;
/// AWS refuses the whole call if one record is larger.
pub const MAX_RECORD_BYTES: usize = 1_000_000;
const RETRY_DELAY: Duration = Duration::from_millis(100);
/// Short, so that waiting senders are served soon after an outage.
const MAX_RETRY_DELAY: Duration = Duration::from_secs(1);
const ATTEMPT_TIMEOUT: Duration = Duration::from_secs(5);

/// How long a record waits for others by default.
pub const LINGER: Duration = Duration::from_millis(100);

struct Entry {
    key: String,
    data: Vec<u8>,
    /// Told once the record is confirmed. A record whose sender stopped
    /// waiting is not sent again.
    confirm: Option<oneshot::Sender<()>>,
    /// Counts the record as held until it is dropped.
    _held: TaskTrackerToken,
}

impl Entry {
    fn size(&self) -> usize {
        self.key.len() + self.data.len()
    }

    fn abandoned(&self) -> bool {
        self.confirm.as_ref().is_some_and(|c| c.is_closed())
    }
}

/// Sends records once. Separate so that refusals and lost answers can be
/// tested.
#[async_trait::async_trait]
trait Put: Send + 'static {
    /// Whether each record was accepted, in order.
    async fn put(&self, records: Vec<(String, Vec<u8>)>) -> Result<Vec<bool>>;
}

struct KinesisPut {
    client: Client,
    stream: String,
}

#[async_trait::async_trait]
impl Put for KinesisPut {
    async fn put(&self, records: Vec<(String, Vec<u8>)>) -> Result<Vec<bool>> {
        let entries = records
            .into_iter()
            .map(|(key, data)| Ok(PutRecordsRequestEntry::builder().partition_key(key).data(Blob::new(data)).build()?))
            .collect::<Result<Vec<_>>>()?;
        let count = entries.len();
        let output = self
            .client
            .put_records()
            .stream_name(&self.stream)
            .set_records(Some(entries))
            .send()
            .await
            .map_err(describe)?;
        let results = output.records();
        if results.len() != count {
            bail!("{} answers for {count} records", results.len());
        }
        if let Some(refused) = results.iter().find(|r| r.error_code().is_some()) {
            tracing::warn!(
                stream = self.stream,
                refused = output.failed_record_count(),
                code = refused.error_code(),
                "Kinesis refused records"
            );
        }
        Ok(results.iter().map(|r| r.error_code().is_none()).collect())
    }
}

#[derive(Clone)]
pub struct KinesisProducer {
    stream: String,
    queue: mpsc::Sender<Entry>,
    /// Records registered since the last flush.
    registered: Arc<Mutex<Vec<oneshot::Receiver<()>>>>,
    /// Counts the records that are queued or being sent.
    held: TaskTracker,
}

impl KinesisProducer {
    /// `queue` is the number of records kept while the stream is unavailable
    /// and `linger` how long one waits for others. `retries` counts sends
    /// that were refused or not answered, and so repeated.
    pub async fn new(stream: &str, queue: usize, linger: Duration, retries: IntCounter) -> Self {
        // Failed sends are repeated here, where they are counted.
        let config = aws_sdk_kinesis::config::Builder::from(&super::aws_config().await)
            .retry_config(RetryConfig::disabled())
            .timeout_config(TimeoutConfig::builder().operation_timeout(ATTEMPT_TIMEOUT).build())
            .build();
        Self::with_client(Client::from_conf(config), stream, queue, linger, retries)
    }

    pub(crate) fn with_client(client: Client, stream: &str, queue: usize, linger: Duration, retries: IntCounter) -> Self {
        let put = KinesisPut { client, stream: stream.to_string() };
        Self::with_put(put, stream, queue, linger, retries)
    }

    fn with_put(put: impl Put, stream: &str, queue: usize, linger: Duration, retries: IntCounter) -> Self {
        let (sender, records) = mpsc::channel(queue);
        tokio::spawn(publish(put, stream.to_string(), records, linger, retries));
        Self { stream: stream.to_string(), queue: sender, registered: Arc::default(), held: TaskTracker::new() }
    }

    fn entry(&self, key: String, data: Vec<u8>, confirm: Option<oneshot::Sender<()>>) -> Result<Entry> {
        let entry = Entry { key, data, confirm, _held: self.held.token() };
        if entry.size() > MAX_RECORD_BYTES {
            bail!("a record of {} bytes is too large for {}", entry.size(), self.stream);
        }
        Ok(entry)
    }

    /// Queues a record and forgets it. Fails when the queue is full.
    pub fn queue(&self, key: String, data: Vec<u8>) -> Result<()> {
        self.queue
            .try_send(self.entry(key, data, None)?)
            .map_err(|_| anyhow!("the queue to {} is full", self.stream))
    }

    /// Sends a record and waits for its confirmation for at most `limit`.
    pub async fn send(&self, key: String, data: Vec<u8>, limit: Duration) -> Result<()> {
        let (confirm, confirmed) = oneshot::channel();
        let entry = self.entry(key, data, Some(confirm))?;
        timeout(limit, async {
            self.queue.send(entry).await.map_err(|_| anyhow!("the producer stopped"))?;
            confirmed.await.context("the producer stopped")
        })
        .await
        .unwrap_or_else(|_| Err(anyhow!("timed out")))
        .with_context(|| format!("publishing to {} failed", self.stream))
    }

    /// Queues a record, waiting while the queue is full. `flush` tells when
    /// it is confirmed.
    pub async fn register(&self, key: String, data: Vec<u8>) -> Result<()> {
        let (confirm, confirmed) = oneshot::channel();
        let entry = self.entry(key, data, Some(confirm))?;
        self.queue.send(entry).await.map_err(|_| anyhow!("the producer stopped"))?;
        self.registered.lock().unwrap().push(confirmed);
        Ok(())
    }

    /// Waits until nothing is queued or being sent, for at most `limit`.
    /// Returns how many records are left. For the end of the process, when
    /// nothing is queued any more.
    pub async fn finish(&self, limit: Duration) -> usize {
        self.held.close();
        let _ = timeout(limit, self.held.wait()).await;
        self.held.len()
    }

    /// Waits until every registered record is confirmed. Gives up only when
    /// `token` is cancelled and the records are still not confirmed after
    /// `grace`.
    pub async fn flush(&self, token: &CancellationToken, grace: Duration) -> Result<()> {
        let registered = std::mem::take(&mut *self.registered.lock().unwrap());
        let count = registered.len();
        let all = async {
            for confirmed in registered {
                confirmed.await.context("the producer stopped")?;
            }
            anyhow::Ok(())
        };
        tokio::select! {
            result = all => result,
            _ = async { token.cancelled().await; sleep(grace).await } => {
                bail!("stopped before all of {count} records were confirmed by {}", self.stream)
            }
        }
    }
}

/// Sends queued records until every producer is dropped and nothing is left.
async fn publish(
    put: impl Put,
    stream: String,
    mut records: mpsc::Receiver<Entry>,
    linger: Duration,
    retries: IntCounter,
) {
    // Refused records first, then new ones.
    let mut batch: VecDeque<Entry> = VecDeque::new();
    // One that did not fit into the last batch.
    let mut left_over: Option<Entry> = None;
    let mut delay = RETRY_DELAY;
    loop {
        batch.retain(|entry| !entry.abandoned());
        let mut bytes: usize = batch.iter().map(Entry::size).sum();
        if batch.is_empty() {
            delay = RETRY_DELAY;
            let first = match left_over.take() {
                Some(entry) => Some(entry),
                None => records.recv().await,
            };
            let Some(first) = first else {
                return;
            };
            bytes = first.size();
            batch.push_back(first);
        }
        let deadline = Instant::now() + linger;
        while batch.len() < MAX_RECORDS && left_over.as_ref().is_none_or(|entry| bytes + entry.size() <= MAX_BYTES) {
            let entry = match left_over.take() {
                Some(entry) => entry,
                None => match timeout_at(deadline, records.recv()).await {
                    Ok(Some(entry)) => entry,
                    Ok(None) | Err(_) => break,
                },
            };
            if bytes + entry.size() > MAX_BYTES {
                left_over = Some(entry);
                break;
            }
            bytes += entry.size();
            batch.push_back(entry);
        }

        let accepted = put.put(batch.iter().map(|entry| (entry.key.clone(), entry.data.clone())).collect()).await;
        match accepted {
            Ok(accepted) => {
                let mut refused = VecDeque::new();
                for (entry, accepted) in batch.drain(..).zip(accepted) {
                    match (accepted, entry.confirm) {
                        (true, Some(confirm)) => drop(confirm.send(())),
                        (true, None) => {}
                        (false, confirm) => refused.push_back(Entry { confirm, ..entry }),
                    }
                }
                batch = refused;
            }
            Err(error) => tracing::error!(
                stream,
                records = batch.len(),
                queued = records.len(),
                error = %format!("{error:#}"),
                "Publishing failed; trying again"
            ),
        }
        if !batch.is_empty() {
            retries.inc();
            sleep(delay).await;
            delay = (delay * 2).min(MAX_RETRY_DELAY);
        }
    }
}

/// A partition key that keeps records with the same parts in order, without
/// showing the parts.
pub fn hashed_key(parts: &[&str]) -> String {
    let mut hash = Sha256::new();
    for part in parts {
        hash.update((part.len() as u64).to_be_bytes());
        hash.update(part);
    }
    hash.finalize()[..16].iter().map(|b| format!("{b:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Keeps what it accepted. Answers calls from `script`, then accepts all.
    #[derive(Clone, Default)]
    struct Fake {
        calls: Arc<Mutex<Vec<Vec<String>>>>,
        accepted: Arc<Mutex<Vec<String>>>,
        script: Arc<Mutex<VecDeque<Answer>>>,
    }

    enum Answer {
        /// Refuses the records at these places.
        Refuse(Vec<usize>),
        /// Accepts everything, but the answer is lost.
        Lost,
        Unavailable,
        Hang,
    }

    #[async_trait::async_trait]
    impl Put for Fake {
        async fn put(&self, records: Vec<(String, Vec<u8>)>) -> Result<Vec<bool>> {
            let values: Vec<String> = records.into_iter().map(|(_, d)| String::from_utf8(d).unwrap()).collect();
            self.calls.lock().unwrap().push(values.clone());
            let answer = self.script.lock().unwrap().pop_front();
            let refused = match answer {
                Some(Answer::Unavailable) => bail!("unavailable"),
                Some(Answer::Hang) => std::future::pending().await,
                Some(Answer::Lost) => {
                    self.accepted.lock().unwrap().extend(values);
                    bail!("connection reset");
                }
                Some(Answer::Refuse(places)) => places,
                None => vec![],
            };
            let results: Vec<bool> = (0..values.len()).map(|i| !refused.contains(&i)).collect();
            let accepted = values.into_iter().zip(&results).filter(|(_, ok)| **ok).map(|(v, _)| v);
            self.accepted.lock().unwrap().extend(accepted);
            Ok(results)
        }
    }

    fn producer(script: impl IntoIterator<Item = Answer>, queue: usize) -> (KinesisProducer, Fake, IntCounter) {
        let fake = Fake { script: Arc::new(Mutex::new(script.into_iter().collect())), ..Default::default() };
        let retries = IntCounter::new("retries", "r").unwrap();
        let producer = KinesisProducer::with_put(fake.clone(), "s", queue, LINGER, retries.clone());
        (producer, fake, retries)
    }

    async fn register(producer: &KinesisProducer, count: usize) {
        for i in 0..count {
            producer.register("k".into(), i.to_string().into_bytes()).await.unwrap();
        }
    }

    async fn flush(producer: &KinesisProducer) -> Result<()> {
        producer.flush(&CancellationToken::new(), Duration::ZERO).await
    }

    fn sizes(fake: &Fake) -> Vec<usize> {
        fake.calls.lock().unwrap().iter().map(Vec::len).collect()
    }

    #[tokio::test(start_paused = true)]
    async fn batches_are_full_or_wait_for_the_linger_time() {
        let (producer, fake, retries) = producer([], 2_000);
        let started = Instant::now();
        register(&producer, 1_100).await;
        flush(&producer).await.unwrap();
        assert_eq!(sizes(&fake), [500, 500, 100]);
        assert_eq!(started.elapsed(), LINGER);
        assert_eq!(retries.get(), 0);
    }

    #[tokio::test(start_paused = true)]
    async fn batches_stay_below_the_size_limit() {
        let (producer, fake, _) = producer([], 100);
        for _ in 0..10 {
            producer.register("k".into(), vec![b'a'; 900_000]).await.unwrap();
        }
        flush(&producer).await.unwrap();
        assert_eq!(sizes(&fake), [4, 4, 2]);
        let error = producer.queue("k".into(), vec![b'a'; MAX_RECORD_BYTES]).unwrap_err();
        assert!(error.to_string().contains("too large"), "{error}");
    }

    #[tokio::test(start_paused = true)]
    async fn only_refused_records_are_sent_again() {
        let (producer, fake, retries) = producer([Answer::Refuse(vec![1, 3]), Answer::Refuse(vec![0])], 100);
        register(&producer, 5).await;
        flush(&producer).await.unwrap();
        assert_eq!(*fake.calls.lock().unwrap(), [vec!["0", "1", "2", "3", "4"], vec!["1", "3"], vec!["1"]]);
        assert_eq!(*fake.accepted.lock().unwrap(), ["0", "2", "4", "3", "1"]);
        assert_eq!(retries.get(), 2);
    }

    #[tokio::test(start_paused = true)]
    async fn a_batch_without_an_answer_is_sent_again() {
        let (producer, fake, retries) = producer([Answer::Lost], 100);
        register(&producer, 2).await;
        flush(&producer).await.unwrap();
        assert_eq!(*fake.accepted.lock().unwrap(), ["0", "1", "0", "1"]);
        assert_eq!(retries.get(), 1);
    }

    #[tokio::test(start_paused = true)]
    async fn a_full_queue_refuses_at_once_and_keeps_what_it_has() {
        let (producer, fake, _) = producer((0..5).map(|_| Answer::Unavailable), 10);
        producer.queue("k".into(), b"first".to_vec()).unwrap();
        // The background task has taken the first record.
        sleep(LINGER * 2).await;
        for i in 0..10 {
            producer.queue("k".into(), i.to_string().into_bytes()).unwrap();
        }
        assert!(producer.queue("k".into(), b"dropped".to_vec()).is_err());
        sleep(Duration::from_secs(60)).await;
        assert_eq!(fake.accepted.lock().unwrap().len(), 11);
        assert!(!fake.accepted.lock().unwrap().contains(&"dropped".to_string()));
    }

    #[tokio::test(start_paused = true)]
    async fn an_unconfirmed_send_fails_in_time_and_is_not_repeated() {
        let (producer, fake, _) = producer((0..6).map(|_| Answer::Unavailable), 10);
        let started = Instant::now();
        let error = producer.send("k".into(), b"a".to_vec(), Duration::from_secs(3)).await.unwrap_err();
        assert_eq!(format!("{error:#}"), "publishing to s failed: timed out");
        assert_eq!(started.elapsed(), Duration::from_secs(3));
        sleep(Duration::from_secs(60)).await;
        assert!(fake.accepted.lock().unwrap().is_empty());
        producer.send("k".into(), b"b".to_vec(), Duration::from_secs(3)).await.unwrap();
        assert_eq!(*fake.accepted.lock().unwrap(), ["b"]);
    }

    #[tokio::test(start_paused = true)]
    async fn stopping_ends_a_flush_that_cannot_finish() {
        let (producer, _, _) = producer([Answer::Hang], 10);
        register(&producer, 1).await;
        let token = CancellationToken::new();
        token.cancel();
        let started = Instant::now();
        assert!(producer.flush(&token, Duration::from_secs(5)).await.is_err());
        assert_eq!(started.elapsed(), Duration::from_secs(5));
    }

    #[tokio::test(start_paused = true)]
    async fn finishing_empties_a_full_queue() {
        let (producer, fake, _) = producer([Answer::Unavailable, Answer::Refuse(vec![0, 7])], 2_000);
        for i in 0..2_000 {
            producer.queue("k".into(), i.to_string().into_bytes()).unwrap();
        }
        assert_eq!(producer.finish(Duration::from_secs(4)).await, 0);
        assert_eq!(fake.accepted.lock().unwrap().len(), 2_000);
        assert_eq!(producer.finish(Duration::from_secs(4)).await, 0, "nothing left to wait for");
    }

    #[tokio::test(start_paused = true)]
    async fn finishing_gives_up_in_time_and_counts_what_is_left() {
        let (producer, _, _) = producer((0..1_000).map(|_| Answer::Unavailable), 2_000);
        for _ in 0..700 {
            producer.queue("k".into(), b"a".to_vec()).unwrap();
        }
        let started = Instant::now();
        assert_eq!(producer.finish(Duration::from_secs(4)).await, 700);
        assert_eq!(started.elapsed(), Duration::from_secs(4));
    }

    #[test]
    fn hashed_keys_tell_their_parts_apart() {
        assert_eq!(hashed_key(&["route", "1.2.3.4"]), hashed_key(&["route", "1.2.3.4"]));
        assert_ne!(hashed_key(&["ab", "c"]), hashed_key(&["a", "bc"]));
        assert_eq!(hashed_key(&["a"]).len(), 32);
    }
}
