use anyhow::{ensure, Context, Result};
use lapin::{
    options::{BasicPublishOptions, ConfirmSelectOptions, ExchangeDeclareOptions},
    types::FieldTable,
    BasicProperties, Channel, Confirmation, Connection, ConnectionProperties, ExchangeKind,
};
use std::{sync::Arc, time::Duration};
use tokio::{sync::RwLock, time::timeout};
use tracing::{info, warn};

use super::messages::DomainStateChangedMessage;
use crate::settings::RabbitMqSettings;

/// Longest wait for RabbitMQ to accept a connection or a message.
const ANSWER_LIMIT: Duration = Duration::from_secs(10);

/// Where the results of checks go.
#[async_trait::async_trait]
pub trait ResultPublisher: Send + Sync {
    /// Whether a result could be published now, as far as known.
    async fn is_ready(&self) -> bool;

    /// Returns an error unless the message was certainly accepted.
    async fn publish_domain_state_changed(&self, message: &DomainStateChangedMessage) -> Result<()>;
}

#[derive(Clone)]
pub struct RabbitMqPublisher {
    channel: Arc<RwLock<Option<Channel>>>,
    // Kept alive alongside the channel: dropping the Connection closes it (and every channel on it).
    connection: Arc<RwLock<Option<Connection>>>,
    settings: RabbitMqSettings,
}

impl RabbitMqPublisher {
    pub async fn new(settings: &RabbitMqSettings) -> Result<Self> {
        let publisher = Self {
            channel: Arc::new(RwLock::new(None)),
            connection: Arc::new(RwLock::new(None)),
            settings: settings.clone(),
        };

        // Try initial connection
        publisher.reconnect().await;

        // Start background reconnection loop
        let publisher_clone = publisher.clone();
        tokio::spawn(async move {
            publisher_clone.reconnection_loop().await;
        });

        Ok(publisher)
    }

    async fn reconnection_loop(&self) {
        loop {
            tokio::time::sleep(tokio::time::Duration::from_secs(self.settings.reconnect_seconds))
                .await;

            let needs_reconnect = {
                let channel = self.channel.read().await;
                match &*channel {
                    Some(ch) => !ch.status().connected(),
                    None => true,
                }
            };

            if needs_reconnect {
                warn!("RabbitMQ publisher disconnected, reconnecting...");
                self.reconnect().await;
            }
        }
    }

    async fn reconnect(&self) {
        let connected = timeout(ANSWER_LIMIT, self.try_connect()).await.context("no answer").and_then(|r| r);
        match connected {
            Ok((conn, channel)) => {
                let mut ch = self.channel.write().await;
                *ch = Some(channel);
                let mut c = self.connection.write().await;
                *c = Some(conn);
                info!(
                    "RabbitMQ publisher connected, exchange: {}",
                    self.settings.domain_state_exchange
                );
            }
            Err(e) => {
                warn!("Failed to connect to RabbitMQ: {}", e);
            }
        }
    }

    async fn try_connect(&self) -> Result<(Connection, Channel)> {
        let conn =
            Connection::connect(&self.settings.uri, ConnectionProperties::default()).await?;
        let channel = conn.create_channel().await?;

        // Enable publisher confirms
        channel
            .confirm_select(ConfirmSelectOptions::default())
            .await?;

        channel
            .exchange_declare(
                self.settings.domain_state_exchange.as_str().into(),
                ExchangeKind::Fanout,
                ExchangeDeclareOptions {
                    durable: true,
                    ..Default::default()
                },
                FieldTable::default(),
            )
            .await?;

        Ok((conn, channel))
    }
}

#[async_trait::async_trait]
impl ResultPublisher for RabbitMqPublisher {
    async fn is_ready(&self) -> bool {
        self.channel.read().await.as_ref().is_some_and(|channel| channel.status().connected())
    }

    async fn publish_domain_state_changed(&self, message: &DomainStateChangedMessage) -> Result<()> {
        let payload = serde_json::to_vec(message)?;
        let published = async {
            let channel = self.channel.read().await;
            let confirmation = channel
                .as_ref()
                .context("not connected to RabbitMQ")?
                .basic_publish(
                    self.settings.domain_state_exchange.as_str().into(),
                    "".into(),
                    BasicPublishOptions::default(),
                    &payload,
                    BasicProperties::default()
                        .with_delivery_mode(2) // persistent
                        .with_content_type("application/json".into()),
                )
                .await?
                .await?;
            ensure!(matches!(confirmation, Confirmation::Ack(_)), "RabbitMQ refused the message");
            Ok(())
        };
        if let Ok(result) = timeout(ANSWER_LIMIT, published).await {
            return result;
        }
        // The connection may be dead without anyone having noticed.
        *self.channel.write().await = None;
        anyhow::bail!("RabbitMQ did not confirm the message in time")
    }
}
