use anyhow::Result;
use futures::StreamExt;
use lapin::{
    options::{BasicAckOptions, BasicConsumeOptions, QueueBindOptions, QueueDeclareOptions},
    types::FieldTable,
    Connection, ConnectionProperties,
};
use shortas_common::shutdown::CancellationToken;
use std::future::Future;
use tracing::{error, info, warn};

use crate::settings::RabbitMqSettings;

/// Configuration for a RabbitMQ consumer
#[derive(Clone)]
pub struct ConsumerConfig {
    pub exchange: String,
    pub routing_key: String,
    pub consumer_tag: String,
}

/// Generic RabbitMQ consumer that handles connection management and message delivery
pub struct RabbitMqConsumer {
    settings: RabbitMqSettings,
    config: ConsumerConfig,
}

impl RabbitMqConsumer {
    pub fn new(settings: RabbitMqSettings, config: ConsumerConfig) -> Self {
        Self { settings, config }
    }

    /// Run the consumer with automatic reconnection until `stop` is cancelled
    ///
    /// The handler function is called for each message received.
    /// If the handler returns Ok(()), the message is acknowledged.
    /// If the handler returns Err, the error is logged but the message is still acknowledged.
    pub async fn run<F, Fut>(&self, stop: &CancellationToken, handler: F) -> Result<()>
    where
        F: Fn(Vec<u8>) -> Fut + Send + Sync,
        Fut: Future<Output = Result<()>> + Send,
    {
        info!("RabbitMQ consumer starting...");

        while !stop.is_cancelled() {
            if let Err(e) = self.consume(stop, &handler).await {
                warn!("RabbitMQ consumer error: {}, reconnecting...", e);
            }

            let delay = tokio::time::Duration::from_secs(self.settings.reconnect_seconds);
            stop.run_until_cancelled(tokio::time::sleep(delay)).await;
        }
        Ok(())
    }

    async fn consume<F, Fut>(&self, stop: &CancellationToken, handler: &F) -> Result<()>
    where
        F: Fn(Vec<u8>) -> Fut + Send + Sync,
        Fut: Future<Output = Result<()>> + Send,
    {
        info!("Connecting to RabbitMQ...");

        let connecting = Connection::connect(&self.settings.uri, ConnectionProperties::default());
        let Some(conn) = stop.run_until_cancelled(connecting).await else { return Ok(()) };
        let conn = conn?;

        let channel = conn.create_channel().await?;

        // Declare exclusive queue for this consumer
        let queue = channel
            .queue_declare(
                "".into(),
                QueueDeclareOptions {
                    exclusive: true,
                    auto_delete: true,
                    ..Default::default()
                },
                FieldTable::default(),
            )
            .await?;

        // Bind to exchange
        channel
            .queue_bind(
                queue.name().as_str().into(),
                self.config.exchange.as_str().into(),
                self.config.routing_key.as_str().into(),
                QueueBindOptions::default(),
                FieldTable::default(),
            )
            .await?;

        info!(
            "Listening on exchange: {}, routing_key: {}",
            self.config.exchange, self.config.routing_key
        );

        let mut consumer = channel
            .basic_consume(
                queue.name().as_str().into(),
                self.config.consumer_tag.as_str().into(),
                BasicConsumeOptions::default(),
                FieldTable::default(),
            )
            .await?;

        while let Some(Some(delivery)) = stop.run_until_cancelled(consumer.next()).await {
            match delivery {
                Ok(delivery) => {
                    if let Err(e) = handler(delivery.data.clone()).await {
                        error!("Error handling message: {}", e);
                    }

                    if let Err(e) = delivery.ack(BasicAckOptions::default()).await {
                        error!("Error acknowledging message: {}", e);
                    }
                }
                Err(e) => {
                    error!("Error receiving message: {}", e);
                    return Err(e.into());
                }
            }
        }

        Ok(())
    }
}
