//! A Kinesis stream as a [`Source`]: one reader for all of its shards.
//!
//! A task per shard fetches records into one bounded channel. When the stream
//! splits or merges shards, a new shard is read only after everything in the
//! shards it came from was handled and committed, so records with the same
//! key stay in order.

use std::{
    collections::{HashMap, HashSet, VecDeque},
    sync::{Arc, Mutex},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use anyhow::{bail, Context, Result};
use aws_sdk_kinesis::{operation::get_records::GetRecordsError, types::ShardIteratorType, Client};
use prometheus::Gauge;
use tokio::{
    sync::mpsc,
    time::{sleep, sleep_until, Instant},
};
use tokio_util::{sync::CancellationToken, task::AbortOnDropHandle};

use crate::{
    reader::{Record, Source},
    settings::KinesisStream,
};

use super::{
    describe,
    lease::{Lease, LeaseTimes, Position},
};

/// Between two reads of a shard. AWS allows five a second.
const POLL: Duration = Duration::from_millis(250);
/// Most records in one read. Four reads a second catch up eight times faster
/// than a shard can be written.
const READ_LIMIT: i32 = 2_000;
/// Reads waiting to be handled, next to one that each shard's task holds.
const QUEUED_READS: usize = 4;
const THROTTLED_DELAY: Duration = Duration::from_secs(1);
/// Between looks for new shards when there is none to read.
const REFRESH: Duration = Duration::from_secs(1);
const LAG_INTERVAL: Duration = Duration::from_secs(1);

/// What a shard's task found.
enum Event {
    Records(String, Vec<(String, Vec<u8>)>),
    /// The shard is closed and has no more records.
    End(String),
    Failed(anyhow::Error),
}

/// A shard, and those it was split or merged from.
#[derive(Debug, Clone)]
struct Shard {
    id: String,
    parents: Vec<String>,
}

/// Reads waiting to be handled in a shard, for measuring the lag.
#[derive(Default)]
struct Backlog {
    /// When the first record of each read arrived in the stream, in
    /// milliseconds, and how many of its records are not handled yet.
    reads: VecDeque<(i64, usize)>,
    /// How far the last read was behind the end of the shard.
    behind: i64,
}

type Backlogs = Arc<Mutex<HashMap<String, Backlog>>>;

pub struct KinesisSource {
    client: Client,
    stream: String,
    lease: Lease,
    positions: HashMap<String, Position>,
    /// Tasks of the shards being read.
    readers: HashMap<String, AbortOnDropHandle<()>>,
    events: mpsc::Receiver<Event>,
    sender: mpsc::Sender<Event>,
    /// Records received and not returned yet: shard, sequence number, value.
    ready: VecDeque<(String, String, Vec<u8>)>,
    /// Last record returned since the last commit, and how many, by shard.
    returned: HashMap<String, (String, usize)>,
    /// Shards read to their end, whose end is not committed yet.
    ended: Vec<String>,
    backlogs: Backlogs,
    _lag: AbortOnDropHandle<()>,
}

impl KinesisSource {
    /// Waits for the lease of the stream, then continues after the committed
    /// positions, or at the oldest record. `None` when `token` was cancelled
    /// while waiting.
    pub async fn connect(stream: &KinesisStream, lag: Gauge, token: &CancellationToken) -> Result<Option<Self>> {
        let config = super::aws_config().await;
        Self::connect_with(
            Client::new(&config),
            aws_sdk_dynamodb::Client::new(&config),
            stream,
            LeaseTimes::default(),
            lag,
            token,
        )
        .await
    }

    pub(crate) async fn connect_with(
        client: Client,
        positions: aws_sdk_dynamodb::Client,
        stream: &KinesisStream,
        times: LeaseTimes,
        lag: Gauge,
        token: &CancellationToken,
    ) -> Result<Option<Self>> {
        let reader = format!("{}/{}", stream.stream, stream.consumer);
        let Some(lease) = Lease::acquire(positions, &stream.positions_table, &reader, times, token).await? else {
            return Ok(None);
        };
        let positions = match lease.positions().await {
            Ok(positions) => positions,
            Err(error) => {
                lease.release().await;
                return Err(error);
            }
        };
        let (sender, events) = mpsc::channel(QUEUED_READS);
        let backlogs = Backlogs::default();
        let mut source = Self {
            client,
            stream: stream.stream.clone(),
            lease,
            positions,
            readers: HashMap::new(),
            events,
            sender,
            ready: VecDeque::new(),
            returned: HashMap::new(),
            ended: Vec::new(),
            backlogs: backlogs.clone(),
            _lag: AbortOnDropHandle::new(tokio::spawn(measure_lag(backlogs, lag))),
        };
        if let Err(error) = source.start_shards().await {
            source.close().await;
            return Err(error);
        }
        Ok(Some(source))
    }

    /// Stops reading and lets another process continue.
    pub async fn close(self) {
        drop(self.readers);
        self.lease.release().await;
    }

    /// Starts reading every shard whose parents are done.
    async fn start_shards(&mut self) -> Result<()> {
        let shards = list_shards(&self.client, &self.stream).await?;
        for shard in startable(&shards, &self.positions) {
            if self.readers.contains_key(&shard) {
                continue;
            }
            tracing::info!(stream = self.stream, shard, "Reading a shard");
            let task = read_shard(
                self.client.clone(),
                self.stream.clone(),
                shard.clone(),
                self.positions.get(&shard).and_then(|p| p.sequence.clone()),
                self.sender.clone(),
                self.backlogs.clone(),
            );
            self.readers.insert(shard, AbortOnDropHandle::new(tokio::spawn(task)));
        }
        Ok(())
    }

    /// Commits the end of ended shards with nothing left to handle, and
    /// starts the shards that waited for them. When dropped halfway, the next
    /// call does it again, which changes nothing.
    async fn finish_shards(&mut self) -> Result<()> {
        let finished: Vec<(String, Position)> = self
            .ended
            .iter()
            .filter(|shard| !self.returned.contains_key(*shard))
            .map(|shard| {
                let sequence = self.positions.get(shard).and_then(|p| p.sequence.clone());
                (shard.clone(), Position { sequence, done: true })
            })
            .collect();
        if finished.is_empty() {
            return Ok(());
        }
        self.lease.commit(&finished).await?;
        for (shard, position) in &finished {
            tracing::info!(stream = self.stream, shard, "Finished a closed shard");
            self.positions.insert(shard.clone(), position.clone());
        }
        self.start_shards().await?;
        for (shard, _) in finished {
            self.ended.retain(|s| *s != shard);
            self.readers.remove(&shard);
            self.backlogs.lock().unwrap().remove(&shard);
        }
        Ok(())
    }

    async fn next_record(&mut self) -> Result<Record> {
        loop {
            if self.lease.lost().is_cancelled() {
                bail!("the lease of the stream was lost");
            }
            self.finish_shards().await?;
            if let Some((shard, sequence, value)) = self.ready.pop_front() {
                let position = format!("{shard}:{sequence}");
                let returned = self.returned.entry(shard).or_default();
                *returned = (sequence, returned.1 + 1);
                return Ok(Record { position, value });
            }
            tokio::select! {
                _ = self.lease.lost().cancelled() => {}
                event = self.events.recv() => match event.context("every shard's task stopped")? {
                    Event::Records(shard, records) => self.ready.extend(
                        records.into_iter().map(|(sequence, value)| (shard.clone(), sequence, value)),
                    ),
                    Event::End(shard) => self.ended.push(shard),
                    Event::Failed(error) => return Err(error),
                },
                // The shards that follow a closed one may be listed late.
                _ = sleep(REFRESH), if self.readers.is_empty() => self.start_shards().await?,
            }
        }
    }
}

#[async_trait::async_trait]
impl Source for KinesisSource {
    async fn next(&mut self) -> Option<Result<Record>> {
        Some(self.next_record().await)
    }

    async fn commit(&mut self) -> Result<()> {
        let positions: Vec<(String, Position)> = self
            .returned
            .iter()
            .map(|(shard, (sequence, _))| {
                (shard.clone(), Position { sequence: Some(sequence.clone()), done: false })
            })
            .collect();
        self.lease.commit(&positions).await?;
        self.positions.extend(positions);
        let mut backlogs = self.backlogs.lock().unwrap();
        for (shard, (_, handled)) in self.returned.drain() {
            backlogs.entry(shard).or_default().handled(handled);
        }
        Ok(())
    }
}

impl Backlog {
    fn handled(&mut self, mut count: usize) {
        while let Some((_, left)) = self.reads.front_mut() {
            if *left > count {
                *left -= count;
                return;
            }
            count -= *left;
            self.reads.pop_front();
        }
    }

    fn lag_millis(&self, now: i64) -> i64 {
        self.reads.front().map_or(self.behind, |(arrived, _)| now - arrived).max(0)
    }
}

async fn measure_lag(backlogs: Backlogs, lag: Gauge) {
    loop {
        let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis() as i64;
        let millis = backlogs.lock().unwrap().values().map(|b| b.lag_millis(now)).max();
        lag.set(millis.unwrap_or(0) as f64 / 1000.0);
        sleep(LAG_INTERVAL).await;
    }
}

/// The shards to read now: not done, and with no parent left to finish. A
/// parent that is no longer listed has no records left.
fn startable(shards: &[Shard], positions: &HashMap<String, Position>) -> Vec<String> {
    let done = |id: &str| positions.get(id).is_some_and(|p| p.done);
    let unfinished: HashSet<&str> = shards.iter().map(|s| s.id.as_str()).filter(|id| !done(id)).collect();
    shards
        .iter()
        .filter(|s| unfinished.contains(s.id.as_str()))
        .filter(|s| !s.parents.iter().any(|p| unfinished.contains(p.as_str())))
        .map(|s| s.id.clone())
        .collect()
}

async fn list_shards(client: &Client, stream: &str) -> Result<Vec<Shard>> {
    let mut shards = Vec::new();
    let mut page: Option<String> = None;
    loop {
        let request = client.list_shards();
        // The name is refused together with a page token.
        let request = match page {
            Some(token) => request.next_token(token),
            None => request.stream_name(stream),
        };
        let found = request
            .send()
            .await
            .map_err(describe)
            .with_context(|| format!("listing the shards of {stream} failed"))?;
        shards.extend(found.shards().iter().map(|s| Shard {
            id: s.shard_id().to_string(),
            parents: [s.parent_shard_id(), s.adjacent_parent_shard_id()]
                .into_iter()
                .flatten()
                .map(String::from)
                .collect(),
        }));
        page = found.next_token().map(String::from);
        if page.is_none() {
            return Ok(shards);
        }
    }
}

async fn iterator(client: &Client, stream: &str, shard: &str, after: Option<&str>) -> Result<Option<String>> {
    let request = client.get_shard_iterator().stream_name(stream).shard_id(shard);
    let request = match after {
        Some(sequence) => request
            .shard_iterator_type(ShardIteratorType::AfterSequenceNumber)
            .starting_sequence_number(sequence),
        None => request.shard_iterator_type(ShardIteratorType::TrimHorizon),
    };
    let found = request
        .send()
        .await
        .map_err(describe)
        .with_context(|| format!("finding the position in {shard} of {stream} failed"))?;
    Ok(found.shard_iterator)
}

/// Sends the records of a shard after `after` until the shard ends, something
/// fails, or the task is dropped.
async fn read_shard(
    client: Client,
    stream: String,
    shard: String,
    after: Option<String>,
    sender: mpsc::Sender<Event>,
    backlogs: Backlogs,
) {
    let event = match read_to_end(&client, &stream, &shard, after, &sender, &backlogs).await {
        Ok(()) => Event::End(shard),
        Err(error) => Event::Failed(error),
    };
    // Fails only when the source is gone.
    let _ = sender.send(event).await;
}

async fn read_to_end(
    client: &Client,
    stream: &str,
    shard: &str,
    mut after: Option<String>,
    sender: &mpsc::Sender<Event>,
    backlogs: &Backlogs,
) -> Result<()> {
    let mut position = iterator(client, stream, shard, after.as_deref()).await?;
    while let Some(current) = position {
        let next_read = Instant::now() + POLL;
        let read = client.get_records().shard_iterator(&current).limit(READ_LIMIT).send().await;
        let read = match read {
            Ok(read) => read,
            Err(error) => match error.as_service_error() {
                // Iterators last five minutes, and the send below waits for
                // as long as the records before it are not handled.
                Some(GetRecordsError::ExpiredIteratorException(_)) => {
                    tracing::info!(stream, shard, "The shard iterator expired; getting another");
                    position = iterator(client, stream, shard, after.as_deref()).await?;
                    continue;
                }
                Some(GetRecordsError::ProvisionedThroughputExceededException(_)) => {
                    tracing::warn!(stream, shard, "Reading the shard is throttled");
                    sleep(THROTTLED_DELAY).await;
                    position = Some(current);
                    continue;
                }
                _ => return Err(describe(error).context(format!("reading {shard} of {stream} failed"))),
            },
        };
        position = read.next_shard_iterator;
        {
            let mut backlogs = backlogs.lock().unwrap();
            let backlog = backlogs.entry(shard.to_string()).or_default();
            backlog.behind = read.millis_behind_latest.unwrap_or(0);
            if let Some(first) = read.records.first() {
                let arrived = first.approximate_arrival_timestamp().and_then(|t| t.to_millis().ok());
                backlog.reads.push_back((arrived.unwrap_or(i64::MAX), read.records.len()));
            }
        }
        if let Some(last) = read.records.last() {
            after = Some(last.sequence_number().to_string());
            let records = read
                .records
                .into_iter()
                .map(|r| (r.sequence_number, r.data.into_inner()))
                .collect();
            if sender.send(Event::Records(shard.to_string(), records)).await.is_err() {
                return Ok(());
            }
        }
        sleep_until(next_read).await;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shard(id: &str, parents: &[&str]) -> Shard {
        Shard { id: id.into(), parents: parents.iter().map(|p| p.to_string()).collect() }
    }

    fn done(ids: &[&str]) -> HashMap<String, Position> {
        ids.iter().map(|id| (id.to_string(), Position { sequence: None, done: true })).collect()
    }

    #[test]
    fn shards_wait_for_their_parents() {
        // 0 split into 2 and 3; then 1 and 2 merged into 4.
        let shards = [
            shard("0", &[]),
            shard("1", &[]),
            shard("2", &["0"]),
            shard("3", &["0"]),
            shard("4", &["1", "2"]),
        ];
        assert_eq!(startable(&shards, &done(&[])), ["0", "1"]);
        assert_eq!(startable(&shards, &done(&["0"])), ["1", "2", "3"]);
        assert_eq!(startable(&shards, &done(&["0", "1"])), ["2", "3"]);
        assert_eq!(startable(&shards, &done(&["0", "1", "2"])), ["3", "4"]);
    }

    #[test]
    fn parents_past_the_retention_time_are_not_waited_for() {
        assert_eq!(startable(&[shard("2", &["0"])], &done(&[])), ["2"]);
    }

    #[test]
    fn the_lag_is_the_age_of_the_oldest_unhandled_read() {
        let mut backlog = Backlog { reads: [(1_000, 3), (4_000, 2)].into(), behind: 7 };
        assert_eq!(backlog.lag_millis(5_000), 4_000);
        backlog.handled(2);
        assert_eq!(backlog.lag_millis(5_000), 4_000);
        backlog.handled(2);
        assert_eq!(backlog.lag_millis(5_000), 1_000);
        backlog.handled(1);
        assert_eq!(backlog.lag_millis(5_000), 7);
    }
}
