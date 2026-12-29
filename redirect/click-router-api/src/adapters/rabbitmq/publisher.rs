use std::{sync::Arc, time::Duration};

use anyhow::{ensure, Result};
use lapin::{
    options::{BasicPublishOptions, ConfirmSelectOptions, ExchangeDeclareOptions},
    types::FieldTable,
    BasicProperties, Channel, Confirmation, Connection, ConnectionProperties, ExchangeKind,
};
use serde::Serialize;
use tokio::{
    sync::{mpsc, watch},
    time::{sleep, timeout},
};
use tracing::{error, info, warn};

use super::{
    messages::{CertificateChangedMessage, ConversionChangedMessage, RouteChangedMessage, UserSettingsChangedMessage},
    settings::RabbitMqSettings,
};

/// Most messages kept while RabbitMQ is away. Later ones are dropped.
const MAX_WAITING: usize = 50_000;
/// Most messages published before waiting for RabbitMQ to confirm them.
const MAX_BATCH: usize = 200;
/// Longest wait for RabbitMQ to accept a connection or a batch.
const ANSWER_LIMIT: Duration = Duration::from_secs(10);

const TRANSIENT: u8 = 1;
const PERSISTENT: u8 = 2;

struct Message {
    exchange: String,
    payload: Vec<u8>,
    delivery_mode: u8,
}

/// Publishes changes in the background, in the order they were made. While
/// RabbitMQ is away they wait in memory, so only stopping the service in that
/// time loses them. A batch interrupted halfway is published again as a whole.
#[derive(Clone)]
pub struct RabbitMqPublisher {
    queue: mpsc::Sender<Message>,
    /// Messages that RabbitMQ has not confirmed yet.
    waiting: Arc<watch::Sender<usize>>,
    settings: RabbitMqSettings,
}

impl RabbitMqPublisher {
    pub fn new(settings: &RabbitMqSettings) -> Self {
        Self::with_capacity(settings, MAX_WAITING)
    }

    fn with_capacity(settings: &RabbitMqSettings, capacity: usize) -> Self {
        let (queue, messages) = mpsc::channel(capacity);
        let waiting = Arc::new(watch::Sender::new(0));
        tokio::spawn(run(settings.clone(), messages, waiting.clone()));
        Self { queue, waiting, settings: settings.clone() }
    }

    /// Waits until everything is published, at most for `limit`. Returns how
    /// many messages were lost.
    pub async fn finish(&self, limit: Duration) -> usize {
        let mut waiting = self.waiting.subscribe();
        if timeout(limit, waiting.wait_for(|n| *n == 0)).await.is_ok() {
            return 0;
        }
        let lost = *self.waiting.borrow();
        error!("Stopping before RabbitMQ confirmed {lost} messages about changes; they are lost");
        lost
    }

    fn send(&self, exchange: &str, delivery_mode: u8, message: &impl Serialize) {
        let payload = match serde_json::to_vec(message) {
            Ok(payload) => payload,
            Err(e) => return warn!("Failed to serialize a message for {exchange}: {e}"),
        };
        // Counted first, so that `finish` can't miss it.
        self.waiting.send_modify(|n| *n += 1);
        if self.queue.try_send(Message { exchange: exchange.to_string(), payload, delivery_mode }).is_err() {
            self.waiting.send_modify(|n| *n -= 1);
            error!("Too many messages are waiting for RabbitMQ; one for {exchange} is lost");
        }
    }

    pub async fn publish_route_changed(&self, message: &RouteChangedMessage) {
        // Persistent: Route Icon Worker's queue outlives a restart of RabbitMQ.
        self.send(&self.settings.route_exchange, PERSISTENT, message);
    }

    /// Publish route changed messages for all routes in a family.
    /// This invalidates cache for master + all child routes.
    pub async fn publish_route_family_changed(
        &self,
        routes: &[crate::model::Route],
        action: super::messages::ChangeAction,
    ) {
        for route in routes {
            self.publish_route_changed(&RouteChangedMessage::from_route(route, action.clone()))
                .await;
        }
    }

    /// Publish route changed messages for all routes in a family with previous destination info.
    /// Used for updates to track destination URL changes.
    pub async fn publish_route_family_updated(
        &self,
        routes: &[crate::model::Route],
        previous_dests: &[Option<String>],
    ) {
        for (route, previous_dest) in routes.iter().zip(previous_dests.iter()) {
            self.publish_route_changed(&RouteChangedMessage::from_route_with_previous(
                route,
                super::messages::ChangeAction::Updated,
                previous_dest.clone(),
            ))
            .await;
        }
    }

    pub async fn publish_user_settings_changed(&self, message: &UserSettingsChangedMessage) {
        self.send(&self.settings.user_settings_exchange, TRANSIENT, message);
    }

    pub async fn publish_certificate_changed(&self, message: &CertificateChangedMessage) {
        self.send(&self.settings.certificate_exchange, TRANSIENT, message);
    }

    pub async fn publish_conversion_changed(&self, message: &ConversionChangedMessage) {
        self.send(&self.settings.conversion_exchange, TRANSIENT, message);
    }
}

/// Dropping the connection closes it and its channel.
type Link = (Connection, Channel);

async fn run(settings: RabbitMqSettings, mut messages: mpsc::Receiver<Message>, waiting: Arc<watch::Sender<usize>>) {
    let mut link: Option<Link> = None;
    let mut batch = Vec::new();
    loop {
        if link.as_ref().is_none_or(|(_, channel)| !channel.status().connected()) {
            link = match timeout(ANSWER_LIMIT, connect(&settings)).await {
                Ok(Ok(connected)) => {
                    info!("RabbitMQ publisher connected");
                    Some(connected)
                }
                failed => {
                    let reason = failed.map_or_else(|_| "no answer".to_string(), |r| r.err().unwrap().to_string());
                    warn!("RabbitMQ publisher can't connect, {} messages wait: {reason}", *waiting.borrow());
                    sleep(Duration::from_secs(settings.reconnect_seconds)).await;
                    continue;
                }
            };
        }
        let Some((_, channel)) = &link else { continue };
        if batch.is_empty() && messages.recv_many(&mut batch, MAX_BATCH).await == 0 {
            return;
        }
        match timeout(ANSWER_LIMIT, publish(channel, &batch)).await {
            Ok(Ok(())) => {
                waiting.send_modify(|n| *n -= batch.len());
                batch.clear();
            }
            failed => {
                warn!("RabbitMQ did not confirm {} messages, publishing them again: {failed:?}", batch.len());
                link = None;
                // RabbitMQ may refuse them again at once, for example when its disk is full.
                sleep(Duration::from_millis(500)).await;
            }
        }
    }
}

async fn connect(settings: &RabbitMqSettings) -> Result<Link> {
    let connection = Connection::connect(&settings.uri, ConnectionProperties::default()).await?;
    let channel = connection.create_channel().await?;
    channel.confirm_select(ConfirmSelectOptions::default()).await?;
    for exchange in [
        &settings.route_exchange,
        &settings.user_settings_exchange,
        &settings.certificate_exchange,
        &settings.conversion_exchange,
    ] {
        channel
            .exchange_declare(
                exchange.as_str().into(),
                ExchangeKind::Fanout,
                ExchangeDeclareOptions { durable: true, ..Default::default() },
                FieldTable::default(),
            )
            .await?;
    }
    Ok((connection, channel))
}

/// Publishes the messages in order, and waits until RabbitMQ has them all.
async fn publish(channel: &Channel, messages: &[Message]) -> Result<()> {
    let mut confirms = Vec::with_capacity(messages.len());
    for message in messages {
        let confirm = channel
            .basic_publish(
                message.exchange.as_str().into(),
                "".into(),
                BasicPublishOptions::default(),
                &message.payload,
                BasicProperties::default().with_delivery_mode(message.delivery_mode),
            )
            .await?;
        confirms.push(confirm);
    }
    for confirm in confirms {
        ensure!(matches!(confirm.await?, Confirmation::Ack(_)), "RabbitMQ refused a message");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use futures::StreamExt;
    use lapin::options::{BasicConsumeOptions, QueueBindOptions, QueueDeclareOptions};
    use std::time::Instant;
    use tokio::net::{TcpListener, TcpStream};

    fn settings(uri: String) -> RabbitMqSettings {
        let name = |kind: &str| format!("test.{}.{kind}", uuid::Uuid::new_v4());
        RabbitMqSettings {
            uri,
            route_exchange: name("routes"),
            user_settings_exchange: name("users"),
            certificate_exchange: name("certificates"),
            conversion_exchange: name("conversions"),
            reconnect_seconds: 1,
        }
    }

    fn send(publisher: &RabbitMqPublisher, n: usize) {
        publisher.send(&publisher.settings.route_exchange, PERSISTENT, &n);
    }

    /// Passes connections on to RabbitMQ until the task is stopped, which also
    /// cuts the open ones.
    fn pass_on(listener: Arc<TcpListener>, server: String) -> tokio::task::JoinHandle<()> {
        tokio::spawn(async move {
            let mut open = tokio::task::JoinSet::new();
            loop {
                let (mut from, _) = listener.accept().await.unwrap();
                let mut to = TcpStream::connect(&server).await.unwrap();
                open.spawn(async move { tokio::io::copy_bidirectional(&mut from, &mut to).await });
            }
        })
    }

    #[tokio::test]
    async fn changes_do_not_wait_for_rabbitmq_and_lost_ones_are_counted() {
        let publisher = RabbitMqPublisher::with_capacity(&settings("amqp://127.0.0.1:9/%2f".into()), 3);
        let start = Instant::now();
        for n in 0..5 {
            send(&publisher, n);
        }
        assert!(start.elapsed() < Duration::from_millis(500));
        assert_eq!(publisher.finish(Duration::from_millis(50)).await, 3, "two did not fit");
    }

    #[tokio::test]
    async fn finishing_without_messages_takes_no_time() {
        let publisher = RabbitMqPublisher::new(&settings("amqp://127.0.0.1:9/%2f".into()));
        assert_eq!(timeout(Duration::from_secs(1), publisher.finish(Duration::from_secs(60))).await, Ok(0));
    }

    /// `TEST_RABBITMQ_ADDRESS=localhost:5672 cargo test -p click-router-api -- --ignored`
    #[tokio::test]
    #[ignore = "needs RabbitMQ"]
    async fn changes_made_while_rabbitmq_is_away_arrive_in_order() {
        let server = std::env::var("TEST_RABBITMQ_ADDRESS").unwrap();
        let listener = Arc::new(TcpListener::bind("127.0.0.1:0").await.unwrap());
        let settings = settings(format!("amqp://guest:guest@{}/%2f", listener.local_addr().unwrap()));

        let direct = RabbitMqSettings { uri: format!("amqp://guest:guest@{server}/%2f"), ..settings.clone() };
        let (_connection, channel) = connect(&direct).await.unwrap();
        let options = QueueDeclareOptions { exclusive: true, ..Default::default() };
        let queue = channel.queue_declare("".into(), options, FieldTable::default()).await.unwrap();
        let (queue, exchange) = (queue.name().as_str(), settings.route_exchange.as_str());
        channel
            .queue_bind(queue.into(), exchange.into(), "".into(), QueueBindOptions::default(), FieldTable::default())
            .await
            .unwrap();
        let options = BasicConsumeOptions { no_ack: true, ..Default::default() };
        let mut received =
            channel.basic_consume(queue.into(), "".into(), options, FieldTable::default()).await.unwrap();

        let network = pass_on(listener.clone(), server.clone());
        let publisher = RabbitMqPublisher::new(&settings);
        let limit = Duration::from_secs(10);
        (0..500).for_each(|n| send(&publisher, n));
        assert_eq!(publisher.finish(limit).await, 0);

        network.abort();
        (500..1000).for_each(|n| send(&publisher, n));
        assert_eq!(publisher.finish(Duration::from_millis(300)).await, 500);
        let _network = pass_on(listener, server);
        (1000..1500).for_each(|n| send(&publisher, n));
        assert_eq!(publisher.finish(limit).await, 0);

        // Batches may repeat; without the repetitions, nothing is missing or out of order.
        let mut next = 0;
        while next < 1500 {
            let delivery = timeout(limit, received.next()).await.unwrap().unwrap().unwrap();
            let n: usize = serde_json::from_slice(&delivery.data).unwrap();
            assert!(n <= next, "{next} is missing before {n}");
            next = next.max(n + 1);
        }
    }
}
