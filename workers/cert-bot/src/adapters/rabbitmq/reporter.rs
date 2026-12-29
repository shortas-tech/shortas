use anyhow::{ensure, Context, Result};
use lapin::{
    options::{BasicPublishOptions, ConfirmSelectOptions, ExchangeDeclareOptions},
    types::FieldTable,
    BasicProperties, Channel, Confirmation, Connection, ConnectionProperties, ExchangeKind,
};
use std::time::Duration;
use tokio::{sync::Mutex, time::timeout};
use tracing::warn;

use super::messages::CertificateReport;
use crate::core::CertificateReporter;
use crate::settings::RabbitMqSettings;

/// Longest that a report may take, connecting included. Orders wait for it.
const REPORT_LIMIT: Duration = Duration::from_secs(3);

/// Publishes to the exchange the Management API listens to. Connects when
/// there is something to report, and again after the connection was lost.
pub struct RabbitMqReporter {
    settings: RabbitMqSettings,
    /// The connection is kept because dropping it closes the channel.
    open: Mutex<Option<(Connection, Channel)>>,
}

impl RabbitMqReporter {
    pub fn new(settings: RabbitMqSettings) -> Self {
        Self { settings, open: Mutex::new(None) }
    }

    async fn connect(&self) -> Result<(Connection, Channel)> {
        let connection = Connection::connect(&self.settings.uri, ConnectionProperties::default()).await?;
        let channel = connection.create_channel().await?;
        channel.confirm_select(ConfirmSelectOptions::default()).await?;
        channel
            .exchange_declare(
                self.settings.certificate_exchange.as_str().into(),
                ExchangeKind::Fanout,
                ExchangeDeclareOptions { durable: true, ..Default::default() },
                FieldTable::default(),
            )
            .await?;
        Ok((connection, channel))
    }

    async fn publish(&self, open: &mut Option<(Connection, Channel)>, report: &CertificateReport) -> Result<()> {
        if !open.as_ref().is_some_and(|(_, channel)| channel.status().connected()) {
            *open = Some(self.connect().await?);
        }
        let (_, channel) = open.as_ref().context("not connected")?;
        let confirmation = channel
            .basic_publish(
                self.settings.certificate_exchange.as_str().into(),
                "".into(),
                BasicPublishOptions::default(),
                &serde_json::to_vec(report)?,
                BasicProperties::default()
                    .with_delivery_mode(2) // persistent
                    .with_content_type("application/json".into()),
            )
            .await?
            .await?;
        ensure!(matches!(confirmation, Confirmation::Ack(_)), "RabbitMQ refused the message");
        Ok(())
    }
}

#[async_trait::async_trait]
impl CertificateReporter for RabbitMqReporter {
    async fn report(&self, report: CertificateReport) {
        let mut open = self.open.lock().await;
        let published = timeout(REPORT_LIMIT, self.publish(&mut open, &report)).await;
        if let Err(e) = published.context("no answer in time").and_then(|result| result) {
            // The connection may be dead without anyone having noticed.
            *open = None;
            warn!("Could not report {:?}, the next check of the domain will: {:#}", report, e);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::DateTime;
    use futures::StreamExt;
    use lapin::options::{BasicConsumeOptions, QueueBindOptions, QueueDeclareOptions};

    fn settings(uri: String, exchange: &str) -> RabbitMqSettings {
        RabbitMqSettings {
            uri,
            domain_exchange: "unused".into(),
            certificate_exchange: exchange.into(),
            reconnect_seconds: 1,
        }
    }

    fn failed() -> CertificateReport {
        CertificateReport::Failed { domain_name: "go.example.com".into() }
    }

    #[tokio::test]
    async fn a_rabbitmq_that_is_down_or_silent_holds_nobody_up() {
        let silent = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let down = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addresses = [silent.local_addr().unwrap(), down.local_addr().unwrap()];
        drop(down);
        for address in addresses {
            let reporter = RabbitMqReporter::new(settings(format!("amqp://{address}/%2f"), "x"));
            let started = std::time::Instant::now();
            reporter.report(failed()).await;
            assert!(started.elapsed() < REPORT_LIMIT + Duration::from_secs(1), "{:?}", started.elapsed());
        }
    }

    /// Needs `TEST_RABBITMQ_ADDRESS`, such as `localhost:5672`, with the
    /// default guest account.
    #[tokio::test]
    #[ignore = "needs RabbitMQ"]
    async fn reports_arrive_also_after_a_lost_connection() {
        let uri = format!("amqp://guest:guest@{}/%2f", std::env::var("TEST_RABBITMQ_ADDRESS").unwrap());
        let exchange = format!("e-{}", uuid::Uuid::new_v4());
        let reporter = RabbitMqReporter::new(settings(uri, &exchange));
        // Creates the exchange; nobody listens yet.
        reporter.report(failed()).await;

        let (_connection, channel) = reporter.connect().await.unwrap();
        let own = QueueDeclareOptions { exclusive: true, auto_delete: true, ..Default::default() };
        let queue = channel.queue_declare("".into(), own, FieldTable::default()).await.unwrap();
        let name = queue.name().as_str();
        channel
            .queue_bind(name.into(), exchange.as_str().into(), "".into(), QueueBindOptions::default(), FieldTable::default())
            .await
            .unwrap();
        let options = BasicConsumeOptions { no_ack: true, ..Default::default() };
        let mut consumer = channel.basic_consume(name.into(), "t".into(), options, FieldTable::default()).await.unwrap();

        reporter.open.lock().await.as_ref().unwrap().0.close(200, "test".into()).await.unwrap();
        let expires_at = DateTime::from_timestamp_millis(1_700_000_300_000).unwrap();
        reporter.report(CertificateReport::Issued { domain_name: "go.example.com".into(), expires_at }).await;
        reporter.report(failed()).await;

        let mut received = Vec::new();
        for _ in 0..2 {
            let delivery = timeout(Duration::from_secs(5), consumer.next()).await.unwrap().unwrap().unwrap();
            received.push(serde_json::from_slice::<serde_json::Value>(&delivery.data).unwrap());
        }
        assert_eq!(
            received,
            [
                serde_json::json!({ "result": "issued", "domain_name": "go.example.com", "expires_at": 1_700_000_300_000_i64 }),
                serde_json::json!({ "result": "failed", "domain_name": "go.example.com" }),
            ]
        );
    }
}
