//! RabbitMQ consumer for processing async messages.

use chrono::{DateTime, Utc};
use futures::StreamExt;
use lapin::{
    options::{
        BasicAckOptions, BasicConsumeOptions, BasicNackOptions, ExchangeDeclareOptions,
        QueueBindOptions, QueueDeclareOptions,
    },
    types::FieldTable,
    Channel, Consumer, ExchangeKind,
};
use serde::{Deserialize, Serialize};
use std::future::Future;
use std::sync::Arc;
use shortas_common::shutdown::CancellationToken;
use tracing::{error, info, warn};

use crate::domain::entities::{CertificateReport, Finding, Findings, SafetyCheck, SafetyVerdict};
use crate::domain::traits::{DomainRepository, RouteSafetyRepository};
use crate::settings::RabbitMqSettings;

use super::connection::{connect, RECONNECT_DELAY};

/// Domain verification message, matching domain-verifier's
/// `DomainStateChangedMessage` wire format. Unused fields are kept out so a
/// field rename on either side fails loudly instead of silently mismatching.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DomainVerificationMessage {
    pub domain_id: String,
    pub status: String,
    pub verification_reason: String,
    /// Milliseconds since the epoch; absent or null when none is scheduled.
    #[serde(default)]
    pub next_check_at: Option<i64>,
}

/// Stores the result of a domain's check. A message for an id that isn't a
/// UUID is ignored.
async fn apply_domain_status(domains: &dyn DomainRepository, msg: &DomainVerificationMessage) -> crate::domain::entities::Result<()> {
    let Ok(domain_id) = uuid::Uuid::parse_str(&msg.domain_id) else {
        return Ok(());
    };
    // domain-verifier serializes its status as lowercase
    // ("verified"/"failed"/"pending" via #[serde(rename_all = "snake_case")]),
    // but DomainVerificationStatus::from_str only recognizes the capitalized
    // form used elsewhere in this app - anything else silently falls back to
    // "Pending". Normalize here.
    let status = match msg.status.to_lowercase().as_str() {
        "verified" => "Verified",
        "failed" => "Failed",
        _ => "Pending",
    };
    let next_check = msg.next_check_at.and_then(chrono::DateTime::from_timestamp_millis);
    domains.update_verification_status(domain_id, status, &msg.verification_reason, next_check).await
}

/// Result of a safety check, matching route-verifier's
/// `RouteStatusChangedMessage` wire format. Unused fields are kept out so a
/// field rename on either side fails loudly instead of silently mismatching.
#[derive(Debug, Clone, Deserialize)]
pub struct RouteStatusMessage {
    pub route_id: String,
    /// `Blocked` or, for a check that found nothing, `Safe`.
    pub new_status: String,
    pub blocked_reason: Option<String>,
    /// Absent from an older route-verifier, which names one threat below.
    pub findings: Option<Findings>,
    pub threat_type: Option<String>,
    pub threat_url: Option<String>,
    /// Milliseconds since the epoch.
    pub checked_at: Option<i64>,
}

impl RouteStatusMessage {
    /// `None` for a status this version doesn't know.
    fn into_check(self) -> Option<SafetyCheck> {
        let verdict = match self.new_status.as_str() {
            "Safe" => SafetyVerdict::Safe,
            "Blocked" => {
                let reason = self.blocked_reason.unwrap_or_else(|| "Safe Browsing".to_string());
                match self.findings.filter(|f| !f.is_empty()) {
                    Some(findings) => SafetyVerdict::Unsafe { reason, findings, complete: true },
                    None => {
                        let named = self.threat_url.zip(self.threat_type);
                        let findings = named.map(|(url, threat)| Finding { url, threat }).into_iter().collect();
                        SafetyVerdict::Unsafe { reason, findings, complete: false }
                    }
                }
            }
            _ => return None,
        };
        let checked_at = self.checked_at.and_then(DateTime::from_timestamp_millis).unwrap_or_else(Utc::now);
        Some(SafetyCheck { checked_at, verdict })
    }
}

/// Pause before a message that couldn't be stored is returned to its queue,
/// which delivers it again at once.
const RETRY_DELAY: std::time::Duration = std::time::Duration::from_secs(1);

/// What to do with a message once it was handled.
#[derive(Debug, PartialEq)]
enum Handled {
    Done,
    Unreadable,
    Retry,
}

/// Apply one result. The router is told through the outbox.
async fn handle_route_status(routes: &dyn RouteSafetyRepository, data: &[u8]) -> Handled {
    let message = match serde_json::from_slice::<RouteStatusMessage>(data) {
        Ok(message) => message,
        Err(e) => {
            warn!("Failed to parse route status message: {}", e);
            return Handled::Unreadable;
        }
    };
    let Ok(route_id) = uuid::Uuid::parse_str(&message.route_id) else {
        warn!("Ignoring the check of a route with a malformed id: {}", message.route_id);
        return Handled::Done;
    };
    if message.new_status == "Blocked" {
        info!("Processing route status: {:?}", message);
    }
    let Some(check) = message.into_check() else { return Handled::Done };
    match routes.apply(route_id, &check).await {
        Ok(()) => Handled::Done,
        Err(e) => {
            error!("Failed to apply a safety check of route {}: {}", route_id, e);
            Handled::Retry
        }
    }
}

async fn handle_domain_status(domains: &dyn DomainRepository, data: &[u8]) -> Handled {
    let msg = match serde_json::from_slice::<DomainVerificationMessage>(data) {
        Ok(msg) => msg,
        Err(e) => {
            warn!("Failed to parse domain verification message: {}", e);
            return Handled::Unreadable;
        }
    };
    info!("Processing domain verification: {:?}", msg);
    match apply_domain_status(domains, &msg).await {
        Ok(()) => Handled::Done,
        Err(e) => {
            error!("Failed to update domain verification: {}", e);
            Handled::Retry
        }
    }
}

/// What Cert Bot reports about a domain's certificate, matching its
/// `CertificateReport` wire format.
#[derive(Debug, Deserialize)]
#[serde(tag = "result", rename_all = "lowercase")]
enum CertificateMessage {
    Issued {
        domain_name: String,
        /// Milliseconds since the epoch.
        #[serde(with = "chrono::serde::ts_milliseconds")]
        expires_at: DateTime<Utc>,
    },
    Failed { domain_name: String },
}

async fn handle_certificate(domains: &dyn DomainRepository, data: &[u8]) -> Handled {
    let (name, report) = match serde_json::from_slice(data) {
        Ok(CertificateMessage::Issued { domain_name, expires_at }) => (domain_name, CertificateReport::Issued { expires_at }),
        Ok(CertificateMessage::Failed { domain_name }) => (domain_name, CertificateReport::Failed),
        Err(e) => {
            warn!("Failed to parse a certificate report: {}", e);
            return Handled::Unreadable;
        }
    };
    match domains.apply_certificate_report(&name, report).await {
        Ok(()) => Handled::Done,
        Err(e) => {
            error!("Failed to store the certificate report for {}: {}", name, e);
            Handled::Retry
        }
    }
}

/// RabbitMQ consumer service.
pub struct RabbitMqConsumer {
    settings: RabbitMqSettings,
}

impl RabbitMqConsumer {
    pub fn new(settings: &RabbitMqSettings) -> Self {
        Self { settings: settings.clone() }
    }

    /// Declare a durable queue, bind it to the given fanout exchange and
    /// consume it. The publishers (domain-verifier, route-verifier)
    /// publish to a fanout exchange rather than directly to a queue, so
    /// without this bind messages are published into the void and silently
    /// dropped - declaring the queue alone is not enough to receive them.
    async fn setup_queue(channel: &Channel, queue_name: &str, exchange_name: &str) -> anyhow::Result<Consumer> {
        channel
            .exchange_declare(
                exchange_name.into(),
                ExchangeKind::Fanout,
                ExchangeDeclareOptions {
                    durable: true,
                    ..Default::default()
                },
                FieldTable::default(),
            )
            .await?;

        channel
            .queue_declare(
                queue_name.into(),
                QueueDeclareOptions {
                    durable: true,
                    ..Default::default()
                },
                FieldTable::default(),
            )
            .await?;

        channel
            .queue_bind(
                queue_name.into(),
                exchange_name.into(),
                "".into(),
                QueueBindOptions::default(),
                FieldTable::default(),
            )
            .await?;

        let consumer = channel
            .basic_consume(
                queue_name.into(),
                "api".into(),
                BasicConsumeOptions::default(),
                FieldTable::default(),
            )
            .await?;

        Ok(consumer)
    }

    /// Consume domain verification results until shutdown.
    pub async fn run_domain_verification_consumer(
        &self,
        domain_repo: Arc<dyn DomainRepository>,
        stop: &CancellationToken,
    ) {
        let handle = |data: Vec<u8>| {
            let domains = domain_repo.clone();
            async move { handle_domain_status(domains.as_ref(), &data).await }
        };
        self.run(&self.settings.domain_verification_queue, &self.settings.domain_state_exchange, stop, handle)
            .await
    }

    /// Consume Cert Bot's reports until shutdown.
    pub async fn run_certificate_consumer(&self, domain_repo: Arc<dyn DomainRepository>, stop: &CancellationToken) {
        let handle = |data: Vec<u8>| {
            let domains = domain_repo.clone();
            async move { handle_certificate(domains.as_ref(), &data).await }
        };
        self.run(&self.settings.certificate_state_queue, &self.settings.certificate_state_exchange, stop, handle)
            .await
    }

    /// Consume Safe Browsing results until shutdown.
    pub async fn run_route_status_consumer(
        &self,
        routes: Arc<dyn RouteSafetyRepository>,
        stop: &CancellationToken,
    ) {
        let handle = |data: Vec<u8>| {
            let routes = routes.clone();
            async move { handle_route_status(routes.as_ref(), &data).await }
        };
        self.run(&self.settings.route_status_queue, &self.settings.route_status_exchange, stop, handle)
            .await
    }

    /// Consumes `queue` until shutdown, connecting again whenever the
    /// connection is lost.
    async fn run<F, Fut>(&self, queue: &str, exchange: &str, stop: &CancellationToken, handle: F)
    where
        F: Fn(Vec<u8>) -> Fut,
        Fut: Future<Output = Handled>,
    {
        while !stop.is_cancelled() {
            if let Err(e) = self.consume(queue, exchange, stop, &handle).await {
                warn!("Consumer of queue {} stopped, reconnecting: {:#}", queue, e);
                stop.run_until_cancelled(tokio::time::sleep(RECONNECT_DELAY)).await;
            }
        }
        info!("Stopped consuming queue: {}", queue);
    }

    /// Consumes `queue` over one connection. Returns an error when that is
    /// lost, and `Ok` once `stop` is cancelled and the message being handled
    /// is confirmed.
    async fn consume<F, Fut>(&self, queue: &str, exchange: &str, stop: &CancellationToken, handle: &F) -> anyhow::Result<()>
    where
        F: Fn(Vec<u8>) -> Fut,
        Fut: Future<Output = Handled>,
    {
        let open = async {
            let connection = connect(&self.settings).await?;
            let channel = connection.create_channel().await?;
            let consumer = Self::setup_queue(&channel, queue, exchange).await?;
            anyhow::Ok((connection, channel, consumer))
        };
        let Some(opened) = stop.run_until_cancelled(open).await else { return Ok(()) };
        let (connection, channel, mut consumer) = opened?;
        info!("Consuming queue: {}", queue);

        while let Some(next) = stop.run_until_cancelled(consumer.next()).await {
            let delivery = next.ok_or_else(|| anyhow::anyhow!("the consumer was closed"))??;
            let tag = delivery.delivery_tag;
            match handle(delivery.data).await {
                Handled::Done => channel.basic_ack(tag, BasicAckOptions::default()).await?,
                Handled::Unreadable => {
                    channel.basic_nack(tag, BasicNackOptions { requeue: false, ..Default::default() }).await?
                }
                Handled::Retry => {
                    stop.run_until_cancelled(tokio::time::sleep(RETRY_DELAY)).await;
                    channel.basic_nack(tag, BasicNackOptions { requeue: true, ..Default::default() }).await?
                }
            };
        }
        // Sends the confirmations that are still on their way.
        connection.close(200, "stopping".into()).await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::entities::ApiError;
    use crate::domain::traits::{MockDomainRepository, MockRouteSafetyRepository};
    use serde_json::{json, Value};

    const ROUTE: &str = "11111111-1111-1111-1111-111111111111";

    /// What a message makes the API apply.
    async fn applied(message: Value) -> Option<SafetyCheck> {
        let seen = Arc::new(std::sync::Mutex::new(None));
        let mut routes = MockRouteSafetyRepository::new();
        let store = seen.clone();
        routes.expect_apply().returning(move |id, check| {
            assert_eq!(id.to_string(), ROUTE);
            *store.lock().unwrap() = Some(check.clone());
            Ok(())
        });
        let handled = handle_route_status(&routes, &serde_json::to_vec(&message).unwrap()).await;
        assert_eq!(handled, Handled::Done);
        let check = seen.lock().unwrap().take();
        check
    }

    fn findings(of: &[(&str, &str)]) -> Findings {
        of.iter().map(|(url, threat)| Finding { url: url.to_string(), threat: threat.to_string() }).collect()
    }

    #[tokio::test]
    async fn every_finding_of_a_result_is_applied() {
        let check = applied(json!({
            "route_id": ROUTE, "link": "x", "previous_status": "Active", "new_status": "Blocked",
            "blocked_reason": "Safe Browsing: MALWARE", "threat_type": "MALWARE", "threat_url": "https://a",
            "findings": [{ "url": "https://b", "threat": "MALWARE" }, { "url": "https://a", "threat": "MALWARE" }],
            "checked_at": 1709913600000_i64, "next_check_at": null,
        }))
        .await
        .unwrap();
        assert_eq!(check.checked_at.timestamp_millis(), 1709913600000);
        let expected = findings(&[("https://a", "MALWARE"), ("https://b", "MALWARE")]);
        let reason = "Safe Browsing: MALWARE".to_string();
        assert_eq!(check.verdict, SafetyVerdict::Unsafe { reason, findings: expected, complete: true });
    }

    #[tokio::test]
    async fn an_older_verifier_names_one_threat_or_none() {
        let named = json!({
            "route_id": ROUTE, "new_status": "Blocked", "blocked_reason": "Safe Browsing: MALWARE",
            "threat_type": "MALWARE", "threat_url": "https://a", "checked_at": 1709913600000_i64,
        });
        let one = findings(&[("https://a", "MALWARE")]);
        let reason = "Safe Browsing: MALWARE".to_string();
        assert_eq!(
            applied(named).await.unwrap().verdict,
            SafetyVerdict::Unsafe { reason, findings: one, complete: false }
        );
        assert_eq!(
            applied(json!({ "route_id": ROUTE, "new_status": "Blocked" })).await.unwrap().verdict,
            SafetyVerdict::Unsafe { reason: "Safe Browsing".into(), findings: findings(&[]), complete: false }
        );
    }

    #[tokio::test]
    async fn passes_are_applied_and_unknown_statuses_are_not() {
        let safe = json!({ "route_id": ROUTE, "new_status": "Safe", "findings": [] });
        assert_eq!(applied(safe).await.unwrap().verdict, SafetyVerdict::Safe);
        assert_eq!(applied(json!({ "route_id": ROUTE, "new_status": "Active" })).await, None);
        assert_eq!(applied(json!({ "route_id": "not-a-uuid", "new_status": "Safe" })).await, None);
    }

    #[tokio::test]
    async fn only_a_failure_to_store_is_retried() {
        let mut routes = MockRouteSafetyRepository::new();
        routes.expect_apply().returning(|_, _| Err(ApiError::internal("down")));
        let message = serde_json::to_vec(&json!({ "route_id": ROUTE, "new_status": "Safe" })).unwrap();
        assert_eq!(handle_route_status(&routes, &message).await, Handled::Retry);
        assert_eq!(handle_route_status(&routes, b"not json").await, Handled::Unreadable);
    }

    /// Messages as domain-verifier sends them, and without the next check.
    #[tokio::test]
    async fn domain_status_is_stored_with_the_next_check() {
        let sent = json!({
            "domain_id": ROUTE, "domain_name": "go.example.com", "owner_id": "u", "status": "failed",
            "verification_reason": "txt_record_missing", "last_check_at": 1700000000000_i64, "next_check_at": 1700000300000_i64,
        });
        let (mut null, mut absent) = (sent.clone(), sent.clone());
        null["next_check_at"] = Value::Null;
        absent.as_object_mut().unwrap().remove("next_check_at");
        for (message, expected) in [(sent, Some(1700000300000)), (null, None), (absent, None)] {
            let mut domains = MockDomainRepository::new();
            domains
                .expect_update_verification_status()
                .withf(move |id, status, reason, next| {
                    id.to_string() == ROUTE
                        && (status, reason) == ("Failed", "txt_record_missing")
                        && next.map(|t| t.timestamp_millis()) == expected
                })
                .times(1)
                .returning(|_, _, _, _| Ok(()));
            apply_domain_status(&domains, &serde_json::from_value(message).unwrap()).await.unwrap();
        }
    }

    /// Messages as Cert Bot sends them. The repository ignores unknown names.
    #[tokio::test]
    async fn certificate_reports_are_stored() {
        let expires_at = DateTime::from_timestamp_millis(1700000300000).unwrap();
        for (message, expected) in [
            (
                json!({ "domain_name": "go.example.com", "result": "issued", "expires_at": 1700000300000_i64 }),
                CertificateReport::Issued { expires_at },
            ),
            (json!({ "domain_name": "go.example.com", "result": "failed" }), CertificateReport::Failed),
        ] {
            let data = serde_json::to_vec(&message).unwrap();
            for (stored, handled) in [(true, Handled::Done), (false, Handled::Retry)] {
                let mut domains = MockDomainRepository::new();
                domains
                    .expect_apply_certificate_report()
                    .withf(move |name, report| (name, *report) == ("go.example.com", expected))
                    .times(1)
                    .returning(move |_, _| if stored { Ok(()) } else { Err(ApiError::internal("db down")) });
                assert_eq!(handle_certificate(&domains, &data).await, handled);
            }
        }
    }

    #[tokio::test]
    async fn an_unreadable_certificate_report_is_dropped() {
        for message in [
            json!({ "domain_name": "go.example.com", "result": "issued" }),
            json!({ "domain_name": "go.example.com", "result": "renewed" }),
            json!({ "result": "failed" }),
        ] {
            let data = serde_json::to_vec(&message).unwrap();
            assert_eq!(handle_certificate(&MockDomainRepository::new(), &data).await, Handled::Unreadable, "{message}");
        }
    }

    /// Forwards connections to RabbitMQ until it is dropped, which cuts them.
    async fn proxy(address: std::net::SocketAddr, to: String) -> tokio::task::JoinSet<()> {
        let listener = tokio::net::TcpListener::bind(address).await.unwrap();
        let mut tasks = tokio::task::JoinSet::new();
        tasks.spawn(async move {
            let mut open = tokio::task::JoinSet::new();
            loop {
                let (mut client, _) = listener.accept().await.unwrap();
                let to = to.clone();
                open.spawn(async move {
                    let mut server = tokio::net::TcpStream::connect(to).await.unwrap();
                    let _ = tokio::io::copy_bidirectional(&mut client, &mut server).await;
                });
            }
        });
        tasks
    }

    /// Needs `TEST_RABBITMQ_ADDRESS`, such as `localhost:5672`, with the
    /// default guest account.
    #[tokio::test]
    #[ignore = "needs RabbitMQ"]
    async fn consumers_and_the_publisher_survive_a_lost_connection() {
        use crate::infrastructure::messaging::NotificationPublisher;
        use lapin::options::{BasicGetOptions, BasicPublishOptions};

        let server = std::env::var("TEST_RABBITMQ_ADDRESS").unwrap();
        let id = uuid::Uuid::new_v4().simple().to_string();
        let address = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap();
        let settings = RabbitMqSettings {
            url: format!("amqp://guest:guest@{address}/%2f"),
            route_status_queue: format!("q-{id}"),
            route_status_exchange: format!("x-{id}"),
            notifications_exchange: format!("n-{id}"),
            notifications_queue: format!("n-{id}"),
            notifications_retry_queue: format!("r-{id}"),
            notifications_dead_queue: format!("d-{id}"),
            ..Default::default()
        };
        let direct = RabbitMqSettings { url: format!("amqp://guest:guest@{server}/%2f"), ..settings.clone() };
        let direct = connect(&direct).await.unwrap();
        let channel = direct.create_channel().await.unwrap();

        let up = proxy(address, server.clone()).await;
        let publisher = NotificationPublisher::new(&settings).await.unwrap();
        let (handled, mut results) = tokio::sync::mpsc::unbounded_channel();
        let mut routes = MockRouteSafetyRepository::new();
        routes.expect_apply().returning(move |_, _| {
            handled.send(()).unwrap();
            Ok(())
        });
        let stop = CancellationToken::new();
        let token = stop.clone();
        let consumer = RabbitMqConsumer::new(&settings);
        let running = tokio::spawn(async move { consumer.run_route_status_consumer(Arc::new(routes), &token).await });

        let send = || async {
            let body = serde_json::to_vec(&json!({ "route_id": ROUTE, "new_status": "Safe" })).unwrap();
            let (exchange, options) = (settings.route_status_exchange.as_str(), BasicPublishOptions::default());
            channel.basic_publish(exchange.into(), "".into(), options, &body, Default::default()).await.unwrap();
        };
        let mut wait = async || tokio::time::timeout(std::time::Duration::from_secs(20), results.recv()).await.unwrap();
        let event = json!({ "notification_id": "test" });

        while channel_consumers(&direct, &settings.route_status_queue).await == 0 {
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        }
        send().await;
        wait().await.unwrap();
        publisher.publish(&event).await.unwrap();

        drop(up);
        // The queue keeps what arrives in the meantime.
        send().await;
        publisher.publish(&event).await.unwrap_err();
        let _up = proxy(address, server).await;
        wait().await.unwrap();
        publisher.publish(&event).await.unwrap();

        for _ in 0..2 {
            let get = channel.basic_get(settings.notifications_queue.as_str().into(), BasicGetOptions { no_ack: true });
            assert!(get.await.unwrap().is_some());
        }
        stop.cancel();
        running.await.unwrap();
        for queue in [&settings.route_status_queue, &settings.notifications_queue, &settings.notifications_retry_queue, &settings.notifications_dead_queue] {
            channel.queue_delete(queue.as_str().into(), Default::default()).await.unwrap();
        }
        for exchange in [settings.route_status_exchange.clone(), settings.notifications_exchange.clone(), format!("{}.retry", settings.notifications_exchange)] {
            channel.exchange_delete(exchange.into(), Default::default()).await.unwrap();
        }
    }

    /// RabbitMQ 4 drops a message after 20 failed deliveries. Version 4.4
    /// doesn't count returned ones, only lost connections, for which
    /// `infra/custom/rabbitmq` has a policy.
    #[tokio::test]
    #[ignore = "needs RabbitMQ"]
    async fn a_result_that_cannot_be_stored_is_kept_after_many_attempts() {
        use lapin::options::BasicPublishOptions;
        const FAILURES: usize = 25;

        let id = uuid::Uuid::new_v4().simple().to_string();
        let settings = RabbitMqSettings {
            url: format!("amqp://guest:guest@{}/%2f", std::env::var("TEST_RABBITMQ_ADDRESS").unwrap()),
            route_status_queue: format!("q-{id}"),
            route_status_exchange: format!("x-{id}"),
            ..Default::default()
        };
        let connection = connect(&settings).await.unwrap();
        let channel = connection.create_channel().await.unwrap();

        let (stored, mut results) = tokio::sync::mpsc::unbounded_channel();
        let failures = std::sync::atomic::AtomicUsize::new(0);
        let mut routes = MockRouteSafetyRepository::new();
        routes.expect_apply().returning(move |_, _| {
            if failures.fetch_add(1, std::sync::atomic::Ordering::SeqCst) < FAILURES {
                return Err(ApiError::internal("down"));
            }
            stored.send(()).unwrap();
            Ok(())
        });
        let stop = CancellationToken::new();
        let token = stop.clone();
        let consumer = RabbitMqConsumer::new(&settings);
        let running = tokio::spawn(async move { consumer.run_route_status_consumer(Arc::new(routes), &token).await });
        while channel_consumers(&connection, &settings.route_status_queue).await == 0 {
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        }

        let body = serde_json::to_vec(&json!({ "route_id": ROUTE, "new_status": "Blocked" })).unwrap();
        let (exchange, options) = (settings.route_status_exchange.as_str(), BasicPublishOptions::default());
        channel.basic_publish(exchange.into(), "".into(), options, &body, Default::default()).await.unwrap();
        let limit = RETRY_DELAY * FAILURES as u32 + std::time::Duration::from_secs(10);
        let result = tokio::time::timeout(limit, results.recv()).await;

        stop.cancel();
        running.await.unwrap();
        channel.queue_delete(settings.route_status_queue.as_str().into(), Default::default()).await.unwrap();
        channel.exchange_delete(settings.route_status_exchange.as_str().into(), Default::default()).await.unwrap();
        assert!(result.is_ok(), "the result was lost");
    }

    /// How many consumers `queue` has; 0 while it does not exist.
    async fn channel_consumers(connection: &lapin::Connection, queue: &str) -> u32 {
        let channel = connection.create_channel().await.unwrap();
        let passive = QueueDeclareOptions { passive: true, ..Default::default() };
        channel.queue_declare(queue.into(), passive, FieldTable::default()).await.map_or(0, |q| q.consumer_count())
    }
}
