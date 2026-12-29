//! Tests against a NATS server with JetStream, at `TEST_NATS_URL`.

use std::{
    ops::Range,
    sync::{
        atomic::{AtomicUsize, Ordering},
        Arc,
    },
    time::Duration,
};

use anyhow::Result;
use async_nats::jetstream::{kv, Context};
use prometheus::IntCounter;
use tokio::{
    net::{TcpListener, TcpStream},
    sync::watch,
    time::{sleep, timeout, Instant},
};
use tokio_util::sync::CancellationToken;

use super::{
    lease::{Lease, LeaseTimes, Position},
    source::NatsSource,
};
use crate::{
    producer::{Producer, LINGER},
    reader::{read, Counters, Handler, ReaderConfig, Record, Source},
    settings::{EventStream, Events, Nats, NatsStream, Provider, StreamConfig},
};

const TIMES: LeaseTimes = LeaseTimes {
    expiry: Duration::from_millis(1_500),
    renew: Duration::from_millis(400),
    poll: Duration::from_millis(100),
};
const LIMIT: Duration = Duration::from_secs(30);
const CHECK: Duration = Duration::from_millis(300);

fn url() -> String {
    std::env::var("TEST_NATS_URL").unwrap_or_else(|_| "nats://localhost:4222".into())
}

/// A stream of its own, and a bucket for all tests.
fn nats() -> Nats {
    Nats {
        url: url(),
        hit_stream: format!("test-{}", uuid::Uuid::new_v4().simple()),
        positions_bucket: "test-positions".into(),
        max_gigabytes: 1,
        ..Default::default()
    }
}

async fn context(nats: &Nats) -> Context {
    let client = super::options(nats).connect(super::servers(nats).unwrap()).await.expect("NATS is not running");
    super::jetstream(client)
}

async fn store() -> kv::Store {
    let nats = nats();
    super::positions(&context(&nats).await, &nats).await.unwrap()
}

fn key() -> String {
    format!("test-{}.c", uuid::Uuid::new_v4().simple())
}

fn at(sequence: u64) -> Position {
    Position { stream: "s".into(), sequence }
}

async fn acquire(store: &kv::Store, key: &str, owner: &str, times: LeaseTimes) -> Lease {
    let token = CancellationToken::new();
    timeout(LIMIT, Lease::acquire(store.clone(), key, owner, times, &token)).await.unwrap().unwrap().unwrap()
}

#[tokio::test]
#[ignore = "needs NATS"]
async fn one_process_has_the_lease_until_it_releases_it() {
    let (store, key) = (store().await, key());
    let first = acquire(&store, &key, "a", TIMES).await;
    assert_eq!(first.position().await, None);
    first.commit(at(7)).await.unwrap();
    // Renewed for longer than it lasts.
    assert!(timeout(TIMES.expiry * 2, acquire(&store, &key, "b", TIMES)).await.is_err());
    assert!(!first.lost().is_cancelled());

    first.release().await;
    let started = Instant::now();
    let second = acquire(&store, &key, "b", TIMES).await;
    assert!(started.elapsed() < TIMES.expiry / 2, "{:?}", started.elapsed());
    assert_eq!(second.position().await, Some(at(7)));
}

#[tokio::test]
#[ignore = "needs NATS"]
async fn a_dead_owner_is_replaced_and_can_no_longer_commit() {
    let (store, key) = (store().await, key());
    // Never renews and doesn't notice that time passed, as a stalled process.
    let stalled = LeaseTimes { renew: Duration::from_secs(600), expiry: Duration::from_secs(600), ..TIMES };
    let first = acquire(&store, &key, "a", stalled).await;
    first.commit(at(1)).await.unwrap();

    let started = Instant::now();
    let second = acquire(&store, &key, "b", TIMES).await;
    assert!(started.elapsed() >= TIMES.expiry, "{:?}", started.elapsed());
    second.commit(at(5)).await.unwrap();

    assert!(first.commit(at(2)).await.is_err());
    assert!(first.lost().is_cancelled());
    // Nor does releasing take it from the new owner.
    first.release().await;
    second.commit(at(6)).await.unwrap();
    assert_eq!(second.position().await, Some(at(6)));
}

#[tokio::test]
#[ignore = "needs NATS"]
async fn an_owner_that_could_not_renew_in_time_gives_up() {
    let (store, key) = (store().await, key());
    let lease = acquire(&store, &key, "a", LeaseTimes { renew: Duration::from_secs(600), ..TIMES }).await;
    sleep(TIMES.expiry + Duration::from_millis(100)).await;
    let error = lease.commit(at(1)).await.unwrap_err();
    assert!(format!("{error:#}").contains("expired"), "{error:#}");
}

#[tokio::test]
#[ignore = "needs NATS"]
async fn an_owner_notices_that_it_was_replaced() {
    let (store, key) = (store().await, key());
    let lease = acquire(&store, &key, "a", TIMES).await;
    store.put(&key, r#"{"owner":"b","position":null}"#.into()).await.unwrap();
    timeout(TIMES.expiry, lease.lost().cancelled()).await.unwrap();
}

#[tokio::test]
#[ignore = "needs NATS"]
async fn an_owner_whose_answer_was_lost_continues() {
    let (store, key) = (store().await, key());
    let lease = acquire(&store, &key, "a", TIMES).await;
    // As written by the owner itself, but it never heard back.
    store.put(&key, r#"{"owner":"a","position":{"stream":"s","sequence":3}}"#.into()).await.unwrap();
    lease.commit(at(4)).await.unwrap();
    assert!(!lease.lost().is_cancelled());
    lease.release().await;
    assert_eq!(acquire(&store, &key, "b", TIMES).await.position().await, Some(at(4)));
}

#[tokio::test]
#[ignore = "needs NATS"]
async fn a_process_takes_its_own_lease_back_at_once() {
    let (store, key) = (store().await, key());
    let lease = acquire(&store, &key, "a", TIMES).await;
    lease.commit(at(1)).await.unwrap();
    drop(lease);
    let started = Instant::now();
    let lease = acquire(&store, &key, "a", TIMES).await;
    assert!(started.elapsed() < TIMES.expiry / 2, "{:?}", started.elapsed());
    assert_eq!(lease.position().await, Some(at(1)));
}

#[tokio::test]
#[ignore = "needs NATS"]
async fn of_several_waiting_processes_one_gets_the_lease() {
    let (store, key) = (store().await, key());
    let taken = Arc::new(AtomicUsize::new(0));
    let tasks: Vec<_> = (0..5)
        .map(|n| {
            let (store, key, taken) = (store.clone(), key.clone(), taken.clone());
            tokio::spawn(async move {
                let lease = acquire(&store, &key, &n.to_string(), TIMES).await;
                assert_eq!(taken.fetch_add(1, Ordering::SeqCst), 0, "two owners at once");
                for sequence in 0..200 {
                    lease.commit(at(sequence)).await.unwrap();
                }
                taken.fetch_sub(1, Ordering::SeqCst);
                lease.release().await;
            })
        })
        .collect();
    for task in tasks {
        task.await.unwrap();
    }
}

/// A stream and what reads it.
struct Setup {
    nats: Nats,
    counters: Counters,
}

impl Setup {
    fn new() -> Self {
        Self { nats: nats(), counters: Counters::unregistered("test").unwrap() }
    }

    async fn producer(&self) -> (Producer, IntCounter) {
        producer(&self.nats).await
    }

    async fn publish(&self, numbers: Range<usize>) {
        let (producer, _) = self.producer().await;
        register(&producer, numbers).await;
        timeout(LIMIT, producer.flush(&CancellationToken::new(), Duration::ZERO)).await.unwrap().unwrap();
    }

    fn stream(&self) -> NatsStream {
        NatsStream { servers: self.nats.clone(), stream: self.nats.hit_stream.clone(), consumer: "c".into() }
    }

    async fn connect(&self, owner: &str) -> NatsSource {
        let (stream, token) = (self.stream(), CancellationToken::new());
        let source = NatsSource::connect_as(owner, &stream, TIMES, CHECK, &self.counters, &token);
        timeout(LIMIT, source).await.unwrap().unwrap().unwrap()
    }

    async fn delete(&self) {
        context(&self.nats).await.delete_stream(&self.nats.hit_stream).await.unwrap();
    }
}

async fn producer(nats: &Nats) -> (Producer, IntCounter) {
    let stream = EventStream { provider: Provider::Nats, nats: nats.clone(), ..Default::default() };
    let retries = IntCounter::new("r", "r").unwrap();
    (Producer::new(&stream, Events::Hits, 50_000, LINGER, retries.clone()).await.unwrap(), retries)
}

async fn register(producer: &Producer, numbers: Range<usize>) {
    for number in numbers {
        producer.register("k".into(), number.to_string().into_bytes()).await.unwrap();
    }
}

async fn take(source: &mut NatsSource, count: usize) -> Vec<usize> {
    let mut numbers = Vec::new();
    for _ in 0..count {
        let record = timeout(LIMIT, source.next()).await.expect("no more records").unwrap().unwrap();
        numbers.push(String::from_utf8(record.value).unwrap().parse().unwrap());
    }
    numbers
}

#[tokio::test]
#[ignore = "needs NATS"]
async fn reading_continues_after_the_committed_record() {
    let setup = Setup::new();
    setup.publish(0..3_000).await;
    let mut first = setup.connect("a").await;
    assert_eq!(take(&mut first, 1_000).await, (0..1_000).collect::<Vec<_>>());
    first.commit().await.unwrap();
    // Read, but not committed.
    take(&mut first, 500).await;
    first.close().await;

    let mut second = setup.connect("b").await;
    assert_eq!(take(&mut second, 2_000).await, (1_000..3_000).collect::<Vec<_>>());
    assert_eq!(setup.counters.deleted.get(), 0);
}

#[tokio::test]
#[ignore = "needs NATS"]
async fn deleted_records_are_counted_and_skipped() {
    let setup = Setup::new();
    setup.publish(0..100).await;
    let mut source = setup.connect("a").await;
    take(&mut source, 10).await;
    source.commit().await.unwrap();
    source.close().await;
    // As a full stream does.
    let stream = context(&setup.nats).await.get_stream(&setup.nats.hit_stream).await.unwrap();
    stream.purge().sequence(31).await.unwrap();

    let mut source = setup.connect("a").await;
    assert_eq!(take(&mut source, 70).await, (30..100).collect::<Vec<_>>());
    assert_eq!(setup.counters.deleted.get(), 20);
}

#[tokio::test]
#[ignore = "needs NATS"]
async fn a_stream_created_again_is_read_from_its_beginning() {
    let setup = Setup::new();
    setup.publish(0..100).await;
    let mut source = setup.connect("a").await;
    take(&mut source, 100).await;
    source.commit().await.unwrap();

    setup.delete().await;
    setup.publish(200..210).await;
    // Noticed while reading, although number 101 never comes.
    assert!(timeout(LIMIT, source.next()).await.unwrap().unwrap().is_err());
    source.close().await;
    let mut source = setup.connect("a").await;
    assert_eq!(take(&mut source, 10).await, (200..210).collect::<Vec<_>>());
}

#[tokio::test]
#[ignore = "needs NATS"]
async fn a_stream_that_lost_its_end_is_read_from_there() {
    let setup = Setup::new();
    setup.publish(0..10).await;
    let mut source = setup.connect("a").await;
    take(&mut source, 10).await;
    source.commit().await.unwrap();
    source.close().await;
    // As if the servers had forgotten records 11 to 50.
    let store = super::positions(&context(&setup.nats).await, &setup.nats).await.unwrap();
    let key = format!("{}.c", setup.nats.hit_stream);
    let value = String::from_utf8(store.get(&key).await.unwrap().unwrap().to_vec()).unwrap();
    store.put(&key, value.replace(r#""sequence":10"#, r#""sequence":50"#).into()).await.unwrap();

    let mut source = setup.connect("a").await;
    setup.publish(10..15).await;
    assert_eq!(take(&mut source, 5).await, (10..15).collect::<Vec<_>>());
}

#[tokio::test]
#[ignore = "needs NATS"]
async fn the_lag_grows_until_records_are_committed() {
    let setup = Setup::new();
    setup.publish(0..10).await;
    let mut source = setup.connect("a").await;
    take(&mut source, 10).await;
    sleep(Duration::from_millis(3_200)).await;
    assert!((2.0..5.0).contains(&setup.counters.lag.get()), "{}", setup.counters.lag.get());
    source.commit().await.unwrap();
    sleep(Duration::from_millis(1_200)).await;
    assert_eq!(setup.counters.lag.get(), 0.0);
}

/// Stores numbers, slowly enough for the readers to overlap.
struct Keep {
    numbers: Arc<std::sync::Mutex<Vec<usize>>>,
}

#[async_trait::async_trait]
impl Handler for Keep {
    async fn handle(&mut self, records: &[Record]) -> Result<()> {
        sleep(Duration::from_millis(20)).await;
        let numbers = records.iter().map(|r| String::from_utf8_lossy(&r.value).parse::<usize>().unwrap());
        self.numbers.lock().unwrap().extend(numbers);
        Ok(())
    }
}

#[tokio::test]
#[ignore = "needs NATS"]
async fn overlapping_readers_handle_each_record_once() {
    let setup = Arc::new(Setup::new());
    setup.publish(0..5_000).await;
    let numbers = Arc::new(std::sync::Mutex::new(vec![]));
    let (active, mut now_active) = tokio::sync::mpsc::unbounded_channel();
    for _ in 0..3 {
        let (setup, numbers, active) = (setup.clone(), numbers.clone(), active.clone());
        tokio::spawn(async move {
            let stream = StreamConfig::Nats(setup.stream());
            let config = ReaderConfig { stream, max_batch: 100, batch_time: Duration::from_millis(20) };
            let mut source = setup.connect(&uuid::Uuid::new_v4().to_string()).await;
            let token = CancellationToken::new();
            active.send(token.clone()).unwrap();
            read(&mut source, &config, &mut Keep { numbers }, &token).await.unwrap();
            source.close().await;
        });
    }
    // Stops each reader while it works and others wait, except the last.
    for _ in 0..2 {
        let token = timeout(LIMIT, now_active.recv()).await.unwrap().unwrap();
        sleep(Duration::from_millis(300)).await;
        token.cancel();
    }
    let _last = timeout(LIMIT, now_active.recv()).await.unwrap().unwrap();
    timeout(LIMIT, async {
        while numbers.lock().unwrap().len() < 5_000 {
            sleep(Duration::from_millis(50)).await;
        }
    })
    .await
    .unwrap();
    let numbers = numbers.lock().unwrap();
    assert_eq!(*numbers, (0..5_000).collect::<Vec<_>>());
}

/// Passes connections on to NATS while switched on.
async fn proxy() -> (String, watch::Sender<bool>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = format!("nats://{}", listener.local_addr().unwrap());
    let (switch, on) = watch::channel(false);
    let target = url().split(',').next().unwrap().trim_start_matches("nats://").to_string();
    tokio::spawn(async move {
        loop {
            let (mut client, _) = listener.accept().await.unwrap();
            let (mut on, target) = (on.clone(), target.clone());
            if !*on.borrow_and_update() {
                continue;
            }
            tokio::spawn(async move {
                let mut server = TcpStream::connect(target).await.unwrap();
                tokio::select! {
                    _ = tokio::io::copy_bidirectional(&mut client, &mut server) => {}
                    _ = on.changed() => {}
                }
            });
        }
    });
    (address, switch)
}

#[tokio::test]
#[ignore = "needs NATS"]
async fn records_queued_before_nats_is_there_are_published() {
    let setup = Setup::new();
    let (address, switch) = proxy().await;
    let (producer, retries) = producer(&Nats { url: address, ..setup.nats.clone() }).await;
    register(&producer, 0..1_000).await;
    sleep(Duration::from_millis(500)).await;
    assert!(retries.get() > 0);
    switch.send(true).unwrap();
    timeout(LIMIT, producer.flush(&CancellationToken::new(), Duration::ZERO)).await.unwrap().unwrap();
    assert_eq!(take(&mut setup.connect("a").await, 1_000).await, (0..1_000).collect::<Vec<_>>());
}

#[tokio::test]
#[ignore = "needs NATS"]
async fn no_record_is_lost_when_connections_break() {
    const COUNT: usize = 30_000;
    let setup = Setup::new();
    let (address, switch) = proxy().await;
    switch.send(true).unwrap();
    let (producer, retries) = producer(&Nats { url: address, ..setup.nats.clone() }).await;
    let breaking = tokio::spawn(async move {
        for _ in 0..5 {
            sleep(Duration::from_millis(150)).await;
            switch.send(false).unwrap();
            sleep(Duration::from_millis(100)).await;
            switch.send(true).unwrap();
        }
        switch
    });
    for start in (0..COUNT).step_by(500) {
        register(&producer, start..start + 500).await;
        sleep(Duration::from_millis(20)).await;
    }
    timeout(LIMIT, producer.flush(&CancellationToken::new(), Duration::ZERO)).await.unwrap().unwrap();
    let _switch = breaking.await.unwrap();
    assert!(retries.get() > 0);

    let mut stream = context(&setup.nats).await.get_stream(&setup.nats.hit_stream).await.unwrap();
    let stored = stream.info().await.unwrap().state.messages as usize;
    let mut numbers = take(&mut setup.connect("a").await, stored).await;
    numbers.sort();
    numbers.dedup();
    assert_eq!(numbers.len(), COUNT);
    println!("{} records were stored twice, after {} retries", stored - COUNT, retries.get());
}
