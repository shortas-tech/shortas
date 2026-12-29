//! Tests against DynamoDB Local and a Kinesis emulator (`make aws-up`).

use std::{
    collections::HashSet,
    sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering},
        Arc, Mutex,
    },
    time::Duration,
};

use anyhow::Result;
use aws_config::{BehaviorVersion, Region, SdkConfig};
use aws_sdk_dynamodb::types::{AttributeDefinition, BillingMode, KeySchemaElement, KeyType, ScalarAttributeType};
use aws_smithy_runtime_api::{
    box_error::BoxError,
    client::{
        interceptors::{
            context::{BeforeDeserializationInterceptorContextMut, BeforeTransmitInterceptorContextRef},
            Intercept,
        },
        runtime_components::RuntimeComponents,
    },
    http::{Response, StatusCode},
};
use aws_smithy_types::{body::SdkBody, config_bag::ConfigBag};
use prometheus::{Gauge, IntCounter};
use tokio::time::{sleep, timeout, Instant};
use tokio_util::sync::CancellationToken;

use super::{
    lease::{Lease, LeaseTimes, Position},
    put::KinesisPut,
    source::KinesisSource,
};
use crate::{
    producer::{hashed_key, Producer, LINGER},
    reader::{read, Handler, ReaderConfig, Record, Source},
    settings::{KinesisStream, StreamConfig},
};

const TIMES: LeaseTimes = LeaseTimes {
    expiry: Duration::from_millis(1_500),
    renew: Duration::from_millis(400),
    poll: Duration::from_millis(100),
};
const LIMIT: Duration = Duration::from_secs(30);

fn config(variable: &str, default: &str) -> SdkConfig {
    let credentials = aws_sdk_dynamodb::config::Credentials::new("local", "local", None, None, "tests");
    SdkConfig::builder()
        .behavior_version(BehaviorVersion::latest())
        .region(Region::new("us-east-1"))
        .endpoint_url(std::env::var(variable).unwrap_or_else(|_| default.into()))
        .credentials_provider(aws_sdk_dynamodb::config::SharedCredentialsProvider::new(credentials))
        .build()
}

fn dynamo() -> aws_sdk_dynamodb::Client {
    aws_sdk_dynamodb::Client::new(&config("AWS_ENDPOINT_URL_DYNAMODB", "http://localhost:8400"))
}

fn kinesis() -> aws_sdk_kinesis::Client {
    aws_sdk_kinesis::Client::new(&config("AWS_ENDPOINT_URL_KINESIS", "http://localhost:4568"))
}

fn unique(name: &str) -> String {
    format!("{name}-{}", uuid::Uuid::new_v4().simple())
}

async fn table() -> String {
    let name = unique("stream-positions");
    let key = |name: &str, kind| KeySchemaElement::builder().attribute_name(name).key_type(kind).build().unwrap();
    let attribute = |name: &str| {
        AttributeDefinition::builder()
            .attribute_name(name)
            .attribute_type(ScalarAttributeType::S)
            .build()
            .unwrap()
    };
    dynamo()
        .create_table()
        .table_name(&name)
        .billing_mode(BillingMode::PayPerRequest)
        .attribute_definitions(attribute("reader"))
        .attribute_definitions(attribute("item"))
        .key_schema(key("reader", KeyType::Hash))
        .key_schema(key("item", KeyType::Range))
        .send()
        .await
        .expect("DynamoDB Local is not running: make aws-up");
    name
}

async fn acquire(table: &str) -> Lease {
    let token = CancellationToken::new();
    timeout(LIMIT, Lease::acquire(dynamo(), table, "s/c", TIMES, &token)).await.unwrap().unwrap().unwrap()
}

fn at(shard: &str, sequence: &str) -> (String, Position) {
    (shard.into(), Position { sequence: Some(sequence.into()), done: false })
}

#[tokio::test]
#[ignore = "needs DynamoDB"]
async fn one_process_has_the_lease_until_it_releases_it() {
    let table = table().await;
    let first = acquire(&table).await;
    first.commit(&[at("a", "1"), at("b", "2")]).await.unwrap();
    // Renewed for longer than it lasts.
    assert!(timeout(TIMES.expiry * 2, acquire(&table)).await.is_err());
    assert!(!first.lost().is_cancelled());

    first.release().await;
    let started = Instant::now();
    let second = acquire(&table).await;
    assert!(started.elapsed() < TIMES.expiry / 2, "{:?}", started.elapsed());
    let positions = second.positions().await.unwrap();
    assert_eq!(positions, [at("a", "1"), at("b", "2")].into());
}

#[tokio::test]
#[ignore = "needs DynamoDB"]
async fn a_dead_owner_is_replaced_and_can_no_longer_commit() {
    let table = table().await;
    // Never renews, as a stalled process.
    let token = CancellationToken::new();
    let stalled = LeaseTimes { renew: Duration::from_secs(600), ..TIMES };
    let first = Lease::acquire(dynamo(), &table, "s/c", stalled, &token).await.unwrap().unwrap();
    first.commit(&[at("a", "1")]).await.unwrap();

    let started = Instant::now();
    let second = acquire(&table).await;
    assert!(started.elapsed() > TIMES.expiry / 2);
    second.commit(&[at("a", "5")]).await.unwrap();

    let error = first.commit(&[at("a", "2")]).await.unwrap_err();
    assert!(error.to_string().contains("another process"), "{error}");
    assert!(first.lost().is_cancelled());
    // Nor does releasing take it from the new owner.
    first.release().await;
    second.commit(&[]).await.unwrap();
    second.commit(&[at("b", "1")]).await.unwrap();
    assert_eq!(second.positions().await.unwrap(), [at("a", "5"), at("b", "1")].into());
}

#[tokio::test]
#[ignore = "needs DynamoDB"]
async fn an_owner_notices_that_it_was_replaced() {
    let table = table().await;
    let first = acquire(&table).await;
    dynamo()
        .update_item()
        .table_name(&table)
        .key("reader", aws_sdk_dynamodb::types::AttributeValue::S("s/c".into()))
        .key("item", aws_sdk_dynamodb::types::AttributeValue::S("lease".into()))
        .update_expression("ADD #counter :one")
        .expression_attribute_names("#counter", "counter")
        .expression_attribute_values(":one", aws_sdk_dynamodb::types::AttributeValue::N("1".into()))
        .send()
        .await
        .unwrap();
    timeout(TIMES.expiry, first.lost().cancelled()).await.unwrap();
}

#[tokio::test]
#[ignore = "needs DynamoDB"]
async fn of_several_waiting_processes_one_gets_the_lease() {
    let table = table().await;
    let taken = Arc::new(AtomicUsize::new(0));
    let tasks: Vec<_> = (0..5)
        .map(|_| {
            let (table, taken) = (table.clone(), taken.clone());
            tokio::spawn(async move {
                let lease = acquire(&table).await;
                assert_eq!(taken.fetch_add(1, Ordering::SeqCst), 0, "two owners at once");
                // More positions than one transaction takes, while renewing.
                let positions: Vec<_> = (0..250).map(|i| at(&i.to_string(), "1")).collect();
                for _ in 0..5 {
                    lease.commit(&positions).await.unwrap();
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
    stream: KinesisStream,
    lag: Gauge,
}

impl Setup {
    async fn new(shards: i32) -> Self {
        let name = unique("clicks");
        kinesis()
            .create_stream()
            .stream_name(&name)
            .shard_count(shards)
            .send()
            .await
            .expect("the Kinesis emulator is not running: make aws-up");
        let setup = Self {
            stream: KinesisStream { stream: name, consumer: "c".into(), positions_table: table().await },
            lag: Gauge::new("lag", "l").unwrap(),
        };
        setup.active().await;
        setup
    }

    /// Waits until the stream can be used or resharded again.
    async fn active(&self) {
        timeout(LIMIT, async {
            loop {
                let found = kinesis().describe_stream_summary().stream_name(&self.stream.stream).send().await.unwrap();
                if found.stream_description_summary().unwrap().stream_status().as_str() == "ACTIVE" {
                    return;
                }
                sleep(Duration::from_millis(50)).await;
            }
        })
        .await
        .unwrap();
    }

    async fn connect_to(&self, client: aws_sdk_kinesis::Client) -> KinesisSource {
        let token = CancellationToken::new();
        let source =
            KinesisSource::connect_with(client, dynamo(), &self.stream, TIMES, self.lag.clone(), &token);
        timeout(LIMIT, source).await.unwrap().unwrap().unwrap()
    }

    async fn connect(&self) -> KinesisSource {
        self.connect_to(kinesis()).await
    }

    /// Publishes `<visitor>:<number>` for every visitor and number.
    async fn publish(&self, visitors: usize, numbers: std::ops::Range<usize>) {
        let retries = IntCounter::new("r", "r").unwrap();
        let stream = &self.stream.stream;
        let put = KinesisPut { client: kinesis(), stream: stream.clone() };
        let producer = Producer::with_put(put, stream, 1_000, LINGER, retries);
        for number in numbers {
            for visitor in 0..visitors {
                let key = hashed_key(&["route", &visitor.to_string()]);
                producer.register(key, format!("{visitor}:{number}").into_bytes()).await.unwrap();
            }
        }
        producer.flush(&CancellationToken::new(), Duration::ZERO).await.unwrap();
    }

    async fn open_shards(&self) -> Vec<(String, u128, u128)> {
        let found = kinesis().list_shards().stream_name(&self.stream.stream).send().await.unwrap();
        found
            .shards()
            .iter()
            .filter(|s| s.sequence_number_range().unwrap().ending_sequence_number().is_none())
            .map(|s| {
                let range = s.hash_key_range().unwrap();
                let number = |text: &str| text.parse().unwrap();
                (s.shard_id().into(), number(range.starting_hash_key()), number(range.ending_hash_key()))
            })
            .collect()
    }

    async fn split(&self) {
        let (shard, start, end) = self.open_shards().await.remove(0);
        kinesis()
            .split_shard()
            .stream_name(&self.stream.stream)
            .shard_to_split(shard)
            .new_starting_hash_key((start + (end - start) / 2).to_string())
            .send()
            .await
            .unwrap();
        self.active().await;
    }

    async fn merge(&self) {
        let mut shards = self.open_shards().await;
        shards.sort_by_key(|s| s.1);
        kinesis()
            .merge_shards()
            .stream_name(&self.stream.stream)
            .shard_to_merge(&shards[0].0)
            .adjacent_shard_to_merge(&shards[1].0)
            .send()
            .await
            .unwrap();
        self.active().await;
    }
}

fn value(record: &Record) -> String {
    String::from_utf8(record.value.clone()).unwrap()
}

async fn take(source: &mut KinesisSource, count: usize) -> Vec<String> {
    timeout(LIMIT, async {
        let mut values = Vec::new();
        while values.len() < count {
            values.push(value(&source.next().await.unwrap().unwrap()));
        }
        values
    })
    .await
    .unwrap()
}

async fn assert_nothing_left(source: &mut KinesisSource) {
    let next = timeout(Duration::from_secs(1), source.next()).await;
    assert!(next.is_err(), "unexpected {next:?}");
}

/// Every number of every visitor once, and in order.
fn assert_complete(values: &[String], visitors: usize, count: usize) {
    assert_eq!(values.len(), visitors * count);
    for visitor in 0..visitors {
        let prefix = format!("{visitor}:");
        let numbers: Vec<usize> =
            values.iter().filter_map(|v| v.strip_prefix(&prefix)).map(|n| n.parse().unwrap()).collect();
        assert_eq!(numbers, (0..count).collect::<Vec<_>>(), "visitor {visitor}");
    }
}

#[tokio::test]
#[ignore = "needs DynamoDB and Kinesis"]
async fn continues_after_the_committed_position() {
    let setup = Setup::new(3).await;
    setup.publish(10, 0..100).await;
    let mut source = setup.connect().await;
    let mut values = take(&mut source, 700).await;
    source.commit().await.unwrap();
    // Read, but never committed.
    take(&mut source, 100).await;
    source.close().await;

    let mut source = setup.connect().await;
    values.extend(take(&mut source, 300).await);
    source.commit().await.unwrap();
    assert_nothing_left(&mut source).await;
    source.close().await;
    assert_complete(&values, 10, 100);

    // With everything committed, only new records are read.
    let mut source = setup.connect().await;
    assert_nothing_left(&mut source).await;
    setup.publish(1, 100..101).await;
    assert_eq!(take(&mut source, 1).await, ["0:100"]);
}

/// Answers some `GetRecords` calls as if their iterator had expired.
#[derive(Debug, Default)]
struct ExpireIterators {
    calls: AtomicUsize,
    /// The call in progress is a `GetRecords`. One shard makes one at a time.
    reading: AtomicBool,
    expired: Arc<AtomicUsize>,
}

impl Intercept for ExpireIterators {
    fn name(&self) -> &'static str {
        "ExpireIterators"
    }

    fn read_before_transmit(
        &self,
        context: &BeforeTransmitInterceptorContextRef<'_>,
        _: &RuntimeComponents,
        _: &mut ConfigBag,
    ) -> Result<(), BoxError> {
        let target = context.request().headers().get("x-amz-target").unwrap_or_default();
        self.reading.store(target.ends_with(".GetRecords"), Ordering::SeqCst);
        Ok(())
    }

    fn modify_before_deserialization(
        &self,
        context: &mut BeforeDeserializationInterceptorContextMut<'_>,
        _: &RuntimeComponents,
        _: &mut ConfigBag,
    ) -> Result<(), BoxError> {
        if self.reading.load(Ordering::SeqCst) && self.calls.fetch_add(1, Ordering::SeqCst) % 3 == 1 {
            self.expired.fetch_add(1, Ordering::SeqCst);
            let body = r#"{"__type":"ExpiredIteratorException","message":"Iterator expired"}"#;
            let mut response = Response::new(StatusCode::try_from(400)?, SdkBody::from(body));
            response.headers_mut().insert("content-type", "application/x-amz-json-1.1");
            *context.response_mut() = response;
        }
        Ok(())
    }
}

#[tokio::test]
#[ignore = "needs DynamoDB and Kinesis"]
async fn an_expired_iterator_loses_and_repeats_nothing() {
    let setup = Setup::new(1).await;
    let expired = Arc::new(AtomicUsize::new(0));
    let expire = ExpireIterators { expired: expired.clone(), ..Default::default() };
    let config = aws_sdk_kinesis::config::Builder::from(&config("AWS_ENDPOINT_URL_KINESIS", "http://localhost:4568"))
        .interceptor(expire)
        .build();
    let mut source = setup.connect_to(aws_sdk_kinesis::Client::from_conf(config)).await;
    let mut values = Vec::new();
    for round in 0..8 {
        setup.publish(2, round * 10..(round + 1) * 10).await;
        values.extend(take(&mut source, 20).await);
        source.commit().await.unwrap();
    }
    assert_nothing_left(&mut source).await;
    assert_complete(&values, 2, 80);
    assert!(expired.load(Ordering::SeqCst) >= 2);
}

#[tokio::test]
#[ignore = "needs DynamoDB and Kinesis"]
async fn splits_and_merges_keep_every_visitor_in_order() {
    let setup = Setup::new(1).await;
    setup.publish(8, 0..50).await;
    setup.split().await;
    setup.publish(8, 50..100).await;

    let mut source = setup.connect().await;
    // The new shards wait until the first one is committed.
    let mut values = take(&mut source, 400).await;
    assert_nothing_left(&mut source).await;
    source.commit().await.unwrap();
    values.extend(take(&mut source, 100).await);
    source.commit().await.unwrap();

    // Another process continues while the stream changes again.
    source.close().await;
    setup.merge().await;
    setup.publish(8, 100..150).await;
    let mut source = setup.connect().await;
    values.extend(take(&mut source, 300).await);
    source.commit().await.unwrap();
    // While being read, too.
    setup.split().await;
    setup.publish(8, 150..200).await;
    while values.len() < 1_600 {
        values.extend(take(&mut source, 1).await);
        source.commit().await.unwrap();
    }
    assert_nothing_left(&mut source).await;
    source.close().await;
    assert_complete(&values, 8, 200);
}

/// Collects values, and waits while `blocked`.
#[derive(Clone, Default)]
struct Collect {
    values: Arc<Mutex<Vec<String>>>,
    blocked: Arc<AtomicBool>,
    handling: Arc<AtomicBool>,
}

#[async_trait::async_trait]
impl Handler for Collect {
    async fn handle(&mut self, records: &[Record]) -> Result<()> {
        self.handling.store(true, Ordering::SeqCst);
        while self.blocked.load(Ordering::SeqCst) {
            sleep(Duration::from_millis(20)).await;
        }
        self.values.lock().unwrap().extend(records.iter().map(value));
        self.handling.store(false, Ordering::SeqCst);
        Ok(())
    }
}

impl Setup {
    /// Reads into `handler` in the background until `token` is cancelled.
    async fn start(&self, handler: &Collect, token: &CancellationToken) -> tokio::task::JoinHandle<Result<()>> {
        let config = ReaderConfig {
            stream: StreamConfig::Kinesis(self.stream.clone()),
            max_batch: 100,
            batch_time: Duration::from_millis(50),
        };
        let mut source = self.connect().await;
        let (mut handler, token) = (handler.clone(), token.clone());
        tokio::spawn(async move {
            let result = read(&mut source, &config, &mut handler, &token).await;
            source.close().await;
            result
        })
    }
}

async fn until(what: &str, condition: impl Fn() -> bool) {
    let wait = async {
        while !condition() {
            sleep(Duration::from_millis(20)).await;
        }
    };
    timeout(LIMIT, wait).await.unwrap_or_else(|_| panic!("timed out waiting: {what}"));
}

#[tokio::test]
#[ignore = "needs DynamoDB and Kinesis"]
async fn stopping_finishes_the_batch_and_hands_over() {
    let setup = Setup::new(2).await;
    setup.publish(4, 0..100).await;
    let handler = Collect::default();
    handler.blocked.store(true, Ordering::SeqCst);
    let token = CancellationToken::new();
    let reading = setup.start(&handler, &token).await;
    until("a batch", || handler.handling.load(Ordering::SeqCst)).await;
    token.cancel();
    sleep(Duration::from_millis(200)).await;
    assert!(!reading.is_finished());
    handler.blocked.store(false, Ordering::SeqCst);
    reading.await.unwrap().unwrap();
    assert!((1..=100).contains(&handler.values.lock().unwrap().len()));

    let (started, token) = (Instant::now(), CancellationToken::new());
    let reading = setup.start(&handler, &token).await;
    assert!(started.elapsed() < TIMES.expiry / 2, "the lease was not released");
    until("the rest", || handler.values.lock().unwrap().len() >= 400).await;
    token.cancel();
    reading.await.unwrap().unwrap();
    assert_complete(&handler.values.lock().unwrap(), 4, 100);
}

#[tokio::test]
#[ignore = "needs DynamoDB and Kinesis"]
async fn a_killed_reader_is_replaced_and_repeats_at_most_a_batch() {
    let setup = Setup::new(2).await;
    setup.publish(4, 0..100).await;
    let handler = Collect::default();
    let reading = setup.start(&handler, &CancellationToken::new()).await;
    until("some", || handler.values.lock().unwrap().len() >= 100).await;
    // Dropped without committing or releasing, as when killed.
    reading.abort();
    let _ = reading.await;

    let token = CancellationToken::new();
    let reading = setup.start(&handler, &token).await;
    let distinct = || handler.values.lock().unwrap().iter().cloned().collect::<HashSet<_>>().len();
    until("every record", || distinct() == 400).await;
    token.cancel();
    reading.await.unwrap().unwrap();
    assert!(handler.values.lock().unwrap().len() <= 500);
}

#[tokio::test]
#[ignore = "needs DynamoDB and Kinesis"]
async fn the_lag_grows_while_a_handler_is_blocked() {
    let setup = Setup::new(2).await;
    let handler = Collect::default();
    handler.blocked.store(true, Ordering::SeqCst);
    let token = CancellationToken::new();
    let reading = setup.start(&handler, &token).await;
    setup.publish(4, 0..100).await;
    until("some lag", || setup.lag.get() > 1.0).await;
    let before = setup.lag.get();
    until("more lag", || setup.lag.get() > before + 1.0).await;
    // Longer than the lease lasts, so it was renewed meanwhile.
    sleep(TIMES.expiry).await;
    handler.blocked.store(false, Ordering::SeqCst);
    until("no lag", || setup.lag.get() == 0.0).await;
    token.cancel();
    reading.await.unwrap().unwrap();
    assert_complete(&handler.values.lock().unwrap(), 4, 100);
}
