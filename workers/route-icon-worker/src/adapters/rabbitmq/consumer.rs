use anyhow::Result;
use futures::StreamExt;
use lapin::{
    options::{
        BasicAckOptions, BasicConsumeOptions, ExchangeDeclareOptions, QueueBindOptions,
        QueueDeclareOptions,
    },
    types::FieldTable,
    Connection, ConnectionProperties, ExchangeKind,
};
use shortas_common::shutdown::CancellationToken;
use tokio::sync::mpsc;
use tracing::{error, info, warn};

use crate::settings::RabbitMqSettings;

use super::messages::RouteChangedMessage;

pub struct RouteEventConsumer {
    settings: RabbitMqSettings,
    message_tx: mpsc::Sender<RouteChangedMessage>,
}

impl RouteEventConsumer {
    pub fn new(settings: RabbitMqSettings, message_tx: mpsc::Sender<RouteChangedMessage>) -> Self {
        Self {
            settings,
            message_tx,
        }
    }

    /// Consumes until `stop` is cancelled, and then closes the message
    /// channel, so that the icon worker stops after the messages in it.
    pub fn start(self, stop: CancellationToken) {
        tokio::spawn(async move {
            while !stop.is_cancelled() {
                info!("RabbitMQ consumer connecting...");
                match self.run_consumer(&stop).await {
                    Ok(_) => {
                        warn!("RabbitMQ consumer disconnected, reconnecting...");
                    }
                    Err(e) => {
                        warn!("RabbitMQ consumer error: {}, reconnecting...", e);
                    }
                }
                let delay = tokio::time::Duration::from_secs(self.settings.reconnect_seconds);
                stop.run_until_cancelled(tokio::time::sleep(delay)).await;
            }
        });
    }

    async fn run_consumer(&self, stop: &CancellationToken) -> Result<()> {
        let connecting = Connection::connect(&self.settings.uri, ConnectionProperties::default());
        let Some(conn) = stop.run_until_cancelled(connecting).await else { return Ok(()) };
        let conn = conn?;
        let channel = conn.create_channel().await?;

        channel
            .exchange_declare(
                self.settings.route_exchange.as_str().into(),
                ExchangeKind::Fanout,
                ExchangeDeclareOptions {
                    durable: true,
                    ..Default::default()
                },
                FieldTable::default(),
            )
            .await?;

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

        channel
            .queue_bind(
                queue.name().as_str().into(),
                self.settings.route_exchange.as_str().into(),
                "".into(),
                QueueBindOptions::default(),
                FieldTable::default(),
            )
            .await?;

        let mut consumer = channel
            .basic_consume(
                queue.name().as_str().into(),
                "route-icon-worker".into(),
                BasicConsumeOptions {
                    no_ack: false,
                    ..Default::default()
                },
                FieldTable::default(),
            )
            .await?;

        info!(
            "RabbitMQ consumer connected, queue: {}",
            queue.name()
        );

        while let Some(Some(delivery)) = stop.run_until_cancelled(consumer.next()).await {
            match delivery {
                Ok(delivery) => {
                    match serde_json::from_slice::<RouteChangedMessage>(&delivery.data) {
                        Ok(msg) => {
                            info!(
                                "Received route event: {:?} route_id={}",
                                msg.action, msg.route_id
                            );
                            if let Err(e) = self.message_tx.send(msg).await {
                                error!("Failed to send message to worker: {}", e);
                            }
                        }
                        Err(e) => {
                            warn!("Failed to deserialize route changed message: {}", e);
                        }
                    }
                    delivery.ack(BasicAckOptions::default()).await?;
                }
                Err(e) => {
                    warn!("Consumer delivery error: {}", e);
                    return Err(e.into());
                }
            }
        }

        Ok(())
    }
}
