use std::{
    collections::{HashSet, VecDeque},
    future::Future,
    time::Duration,
};

use anyhow::{Context, Result};
use futures::{stream::FuturesUnordered, StreamExt};
use lapin::{
    message::Delivery,
    options::{
        BasicAckOptions, BasicConsumeOptions, BasicQosOptions, ExchangeDeclareOptions, QueueBindOptions,
        QueueDeclareOptions,
    },
    types::{AMQPValue, FieldTable},
    Channel, Connection, ConnectionProperties, Consumer, ExchangeKind,
};
use shortas_common::shutdown::CancellationToken;
use tracing::{info, warn};

use crate::settings::RabbitMqSettings;

use super::messages::RouteChangedMessage;

/// Links handled at the same time.
const MAX_RUNNING: usize = 8;
/// Events RabbitMQ sends ahead of their confirmation, so that others can go
/// first while several events of one link wait for each other.
const PREFETCH: u16 = 100;
/// Beyond this the oldest events are dropped. A worker that is off for long
/// must not fill the broker.
const MAX_QUEUED: i32 = 100_000;

/// Reads link events from a queue that all copies of the worker share.
/// RabbitMQ gives them to one copy at a time.
pub struct RouteEventConsumer {
    settings: RabbitMqSettings,
}

impl RouteEventConsumer {
    pub fn new(settings: RabbitMqSettings) -> Self {
        Self { settings }
    }

    /// Passes events to `handle` until `stop` is cancelled and the events in
    /// progress are handled. Connects again whenever the connection is lost.
    pub async fn run<F, Fut>(&self, stop: &CancellationToken, handle: F)
    where
        F: Fn(RouteChangedMessage) -> Fut,
        Fut: Future<Output = ()>,
    {
        while !stop.is_cancelled() {
            if let Err(error) = self.consume(stop, &handle).await {
                warn!("Stopped reading link events, reconnecting: {error:#}");
                let delay = Duration::from_secs(self.settings.reconnect_seconds);
                stop.run_until_cancelled(tokio::time::sleep(delay)).await;
            }
        }
    }

    /// Reads over one connection. When that is lost, whatever is in progress
    /// is dropped, because another copy may already be repeating it.
    async fn consume<F, Fut>(&self, stop: &CancellationToken, handle: &F) -> Result<()>
    where
        F: Fn(RouteChangedMessage) -> Fut,
        Fut: Future<Output = ()>,
    {
        let open = async {
            let connection = Connection::connect(&self.settings.uri, ConnectionProperties::default()).await?;
            let channel = connection.create_channel().await?;
            let consumer = self.subscribe(&channel).await?;
            anyhow::Ok((connection, channel, consumer))
        };
        let Some(opened) = stop.run_until_cancelled(open).await else { return Ok(()) };
        // The channel closes when it is dropped.
        let (connection, _channel, mut deliveries) = opened?;
        info!("Reading link events from queue {}", self.settings.route_queue);

        let mut waiting: VecDeque<(RouteChangedMessage, Delivery)> = VecDeque::new();
        let mut busy: HashSet<String> = HashSet::new();
        let mut running = FuturesUnordered::new();
        loop {
            while !stop.is_cancelled() && running.len() < MAX_RUNNING {
                // The first one of a link is its oldest, so they stay in order.
                let Some(next) = waiting.iter().position(|(event, _)| !busy.contains(&event.route_id)) else { break };
                let (event, delivery) = waiting.remove(next).expect("the position was just found");
                let route_id = event.route_id.clone();
                busy.insert(route_id.clone());
                running.push(async move {
                    handle(event).await;
                    (route_id, delivery)
                });
            }
            if stop.is_cancelled() && running.is_empty() {
                break;
            }
            tokio::select! {
                _ = stop.cancelled(), if !stop.is_cancelled() => {}
                Some((route_id, delivery)) = running.next() => {
                    delivery.ack(BasicAckOptions::default()).await?;
                    busy.remove(&route_id);
                }
                delivery = deliveries.next() => {
                    let delivery = delivery.context("the consumer was closed")??;
                    match serde_json::from_slice::<RouteChangedMessage>(&delivery.data) {
                        Ok(event) => waiting.push_back((event, delivery)),
                        Err(error) => {
                            warn!("Skipping an unreadable link event: {error}");
                            delivery.ack(BasicAckOptions::default()).await?;
                        }
                    }
                }
            }
        }
        // Sends the last confirmations and returns the waiting events.
        connection.close(200, "stopping".into()).await?;
        Ok(())
    }

    async fn subscribe(&self, channel: &Channel) -> Result<Consumer> {
        let (exchange, queue) = (self.settings.route_exchange.as_str(), self.settings.route_queue.as_str());
        let durable = ExchangeDeclareOptions { durable: true, ..Default::default() };
        channel.exchange_declare(exchange.into(), ExchangeKind::Fanout, durable, FieldTable::default()).await?;

        // The type is left to the broker's default. Changing any of these
        // later needs a new queue name.
        let mut arguments = FieldTable::default();
        arguments.insert("x-single-active-consumer".into(), AMQPValue::Boolean(true));
        arguments.insert("x-max-length".into(), AMQPValue::LongInt(MAX_QUEUED));
        let durable = QueueDeclareOptions { durable: true, ..Default::default() };
        channel.queue_declare(queue.into(), durable, arguments).await?;
        channel
            .queue_bind(queue.into(), exchange.into(), "".into(), QueueBindOptions::default(), FieldTable::default())
            .await?;

        channel.basic_qos(PREFETCH, BasicQosOptions::default()).await?;
        let options = BasicConsumeOptions::default();
        Ok(channel.basic_consume(queue.into(), "route-icon-worker".into(), options, FieldTable::default()).await?)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use lapin::{options::BasicPublishOptions, BasicProperties};
    use tokio::{task::JoinHandle, time::Instant};

    use super::*;

    /// Which copy handled which event of which link, once it was done.
    type Log = Arc<Mutex<Vec<(&'static str, String, String)>>>;

    /// An exchange and a queue of its own. Run with
    /// `TEST_RABBITMQ_URL=amqp://... cargo test -- --ignored`.
    struct Broker {
        settings: RabbitMqSettings,
        connection: Connection,
        channel: Channel,
        log: Log,
        /// Events whose handling began.
        begun: Arc<Mutex<Vec<String>>>,
    }

    impl Broker {
        async fn new() -> Self {
            let uri = std::env::var("TEST_RABBITMQ_URL").unwrap();
            let name = format!("icons-{}", uuid::Uuid::new_v4().simple());
            let settings =
                RabbitMqSettings { uri, route_exchange: name.clone(), route_queue: name, reconnect_seconds: 1 };
            let connection = Connection::connect(&settings.uri, ConnectionProperties::default()).await.unwrap();
            let channel = connection.create_channel().await.unwrap();
            // Creates the queue, as an earlier worker would have.
            let setup = connection.create_channel().await.unwrap();
            RouteEventConsumer::new(settings.clone()).subscribe(&setup).await.unwrap();
            setup.close(200, "".into()).await.unwrap();
            Self { settings, connection, channel, log: Log::default(), begun: Default::default() }
        }

        async fn drop(self) {
            let name = self.settings.route_queue.as_str();
            self.channel.queue_delete(name.into(), Default::default()).await.unwrap();
            self.channel.exchange_delete(name.into(), Default::default()).await.unwrap();
            self.connection.close(200, "".into()).await.unwrap();
        }

        async fn publish(&self, link: &str, dest: &str) {
            let event = serde_json::json!({
                "routeId": link, "action": "Updated",
                "public": {
                    "switch": "main", "link": "l", "dest": dest, "destFormat": "Http", "code": null, "ttl": null,
                    "status": "Active", "terminal": "External", "properties": {}
                }
            });
            self.publish_raw(&serde_json::to_vec(&event).unwrap()).await;
        }

        async fn publish_raw(&self, body: &[u8]) {
            let (exchange, options) = (self.settings.route_exchange.as_str(), BasicPublishOptions::default());
            let properties = BasicProperties::default();
            self.channel.basic_publish(exchange.into(), "".into(), options, body, properties).await.unwrap();
        }

        /// Runs a copy that needs `delay` for destinations called "slow".
        fn copy(&self, name: &'static str, delay: Duration) -> (CancellationToken, JoinHandle<()>) {
            let consumer = RouteEventConsumer::new(self.settings.clone());
            let (log, begun, stop) = (self.log.clone(), self.begun.clone(), CancellationToken::new());
            let stopped = stop.clone();
            let task = tokio::spawn(async move {
                let handle = |event: RouteChangedMessage| {
                    let (log, begun) = (log.clone(), begun.clone());
                    async move {
                        let dest = event.dest().unwrap().to_string();
                        begun.lock().unwrap().push(dest.clone());
                        if dest.starts_with("slow") {
                            tokio::time::sleep(delay).await;
                        }
                        log.lock().unwrap().push((name, event.route_id, dest));
                    }
                };
                consumer.run(&stopped, handle).await;
            });
            (stop, task)
        }

        fn log(&self) -> Vec<(&'static str, String, String)> {
            self.log.lock().unwrap().clone()
        }

        async fn wait_for(&self, handled: usize) {
            wait_until(|| self.log().len() >= handled).await;
        }

        async fn queued(&self) -> u32 {
            let passive = QueueDeclareOptions { passive: true, durable: true, ..Default::default() };
            let name = self.settings.route_queue.as_str();
            self.channel.queue_declare(name.into(), passive, FieldTable::default()).await.unwrap().message_count()
        }
    }

    async fn wait_until(done: impl Fn() -> bool) {
        let started = Instant::now();
        while !done() {
            assert!(started.elapsed() < Duration::from_secs(20), "waited too long");
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    }

    async fn stop_all(copies: impl IntoIterator<Item = (CancellationToken, JoinHandle<()>)>) {
        for (stop, task) in copies {
            stop.cancel();
            task.await.unwrap();
        }
    }

    const NEVER: Duration = Duration::from_secs(3600);

    #[tokio::test]
    #[ignore = "needs RabbitMQ"]
    async fn one_of_two_copies_handles_each_event_once() {
        let broker = Broker::new().await;
        let copies = [broker.copy("a", Duration::ZERO), broker.copy("b", Duration::ZERO)];
        for n in 0..200 {
            broker.publish(&format!("link-{n}"), "fast").await;
        }
        broker.wait_for(200).await;
        tokio::time::sleep(Duration::from_millis(500)).await;

        let log = broker.log();
        assert_eq!(log.len(), 200);
        assert_eq!(log.iter().map(|(_, link, _)| link).collect::<HashSet<_>>().len(), 200);
        assert!(log.iter().all(|(name, ..)| *name == log[0].0));
        stop_all(copies).await;
        broker.drop().await;
    }

    #[tokio::test]
    #[ignore = "needs RabbitMQ"]
    async fn events_wait_while_no_copy_runs_and_unreadable_ones_are_skipped() {
        let broker = Broker::new().await;
        broker.publish_raw(b"not json").await;
        broker.publish("link", "fast").await;
        let copy = broker.copy("a", Duration::ZERO);
        broker.wait_for(1).await;
        stop_all([copy]).await;
        assert_eq!(broker.queued().await, 0);
        broker.drop().await;
    }

    #[tokio::test]
    #[ignore = "needs RabbitMQ"]
    async fn an_interrupted_event_is_handled_by_the_next_copy() {
        let broker = Broker::new().await;
        let (_stop, a) = broker.copy("a", NEVER);
        broker.publish("link", "slow").await;
        wait_until(|| broker.begun.lock().unwrap().len() == 1).await;
        let b = broker.copy("b", Duration::ZERO);

        a.abort();
        broker.wait_for(1).await;

        assert_eq!(broker.log(), [("b", "link".to_string(), "slow".to_string())]);
        stop_all([b]).await;
        broker.drop().await;
    }

    #[tokio::test]
    #[ignore = "needs RabbitMQ"]
    async fn changes_of_a_link_stay_in_order_and_others_do_not_wait() {
        let broker = Broker::new().await;
        // Seven slow links, so that one place is left for all others.
        for n in 0..7 {
            broker.publish(&format!("changed-{n}"), "slow").await;
            broker.publish(&format!("changed-{n}"), "then fast").await;
        }
        for n in 0..50 {
            broker.publish(&format!("other-{n}"), "fast").await;
        }
        let copy = broker.copy("a", Duration::from_secs(1));
        broker.wait_for(64).await;

        let log = broker.log();
        assert!(log[..50].iter().all(|(_, link, _)| link.starts_with("other")), "{log:?}");
        for n in 0..7 {
            let link = format!("changed-{n}");
            let of_link: Vec<_> = log.iter().filter(|(_, l, _)| *l == link).map(|(.., dest)| dest.as_str()).collect();
            assert_eq!(of_link, ["slow", "then fast"]);
        }
        stop_all([copy]).await;
        broker.drop().await;
    }

    #[tokio::test]
    #[ignore = "needs RabbitMQ"]
    async fn a_stopping_copy_finishes_and_leaves_the_rest() {
        let broker = Broker::new().await;
        for n in 0..20 {
            broker.publish(&format!("link-{n}"), "slow").await;
        }
        let a = broker.copy("a", Duration::from_millis(500));
        wait_until(|| broker.begun.lock().unwrap().len() == MAX_RUNNING).await;
        let b = broker.copy("b", Duration::ZERO);
        stop_all([a]).await;
        broker.wait_for(20).await;

        let log = broker.log();
        assert_eq!(log.iter().map(|(_, link, _)| link).collect::<HashSet<_>>().len(), 20);
        assert_eq!(log.iter().filter(|(name, ..)| *name == "a").count(), MAX_RUNNING);
        stop_all([b]).await;
        assert_eq!((broker.log().len(), broker.queued().await), (20, 0));
        broker.drop().await;
    }

    #[tokio::test]
    #[ignore = "needs RabbitMQ"]
    async fn a_full_queue_drops_the_oldest_events() {
        let broker = Broker::new().await;
        for n in 0..MAX_QUEUED + 500 {
            broker.publish_raw(n.to_string().as_bytes()).await;
        }
        let started = Instant::now();
        while broker.queued().await != MAX_QUEUED as u32 {
            assert!(started.elapsed() < Duration::from_secs(60), "{} queued", broker.queued().await);
            tokio::time::sleep(Duration::from_millis(200)).await;
        }
        let reading = broker.connection.create_channel().await.unwrap();
        let mut events = RouteEventConsumer::new(broker.settings.clone()).subscribe(&reading).await.unwrap();
        assert_eq!(events.next().await.unwrap().unwrap().data, b"500");
        reading.close(200, "".into()).await.unwrap();
        broker.drop().await;
    }
}
