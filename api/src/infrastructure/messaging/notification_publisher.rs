//! Publishes `PublishNotificationEvent` outbox payloads onto the
//! notifications exchange for `notification-worker` to consume.

use lapin::{
    options::{BasicPublishOptions, ConfirmSelectOptions},
    BasicProperties, Channel, Connection,
};
use tokio::sync::Mutex;
use tracing::info;

use crate::settings::RabbitMqSettings;

use super::connection::connect;
use super::notification_topology::declare_notification_topology;

struct Link {
    channel: Channel,
    // Kept with the channel: dropping the connection closes it.
    _connection: Connection,
}

pub struct NotificationPublisher {
    settings: RabbitMqSettings,
    /// Empty after a failure, until the next message connects again.
    link: Mutex<Option<Link>>,
}

impl NotificationPublisher {
    pub async fn new(settings: &RabbitMqSettings) -> anyhow::Result<Self> {
        let link = Self::link(settings).await?;
        Ok(Self { settings: settings.clone(), link: Mutex::new(Some(link)) })
    }

    async fn link(settings: &RabbitMqSettings) -> anyhow::Result<Link> {
        let connection = connect(settings).await?;
        let channel = connection.create_channel().await?;
        channel
            .confirm_select(ConfirmSelectOptions::default())
            .await?;

        declare_notification_topology(&channel, settings).await?;

        info!(
            "NotificationPublisher connected, publishing to exchange '{}'",
            settings.notifications_exchange
        );

        Ok(Link { channel, _connection: connection })
    }

    /// Publish an already-serialized `NotificationEvent` (an outbox
    /// message's payload). Routing key is the event's `notification_id`.
    /// Connects again if the connection was lost.
    pub async fn publish(&self, event_payload: &serde_json::Value) -> anyhow::Result<()> {
        let notification_id = event_payload["notification_id"]
            .as_str()
            .ok_or_else(|| anyhow::anyhow!("Missing notification_id"))?;

        let body = serde_json::to_vec(event_payload)?;

        let mut slot = self.link.lock().await;
        // Taken out, and only put back when the message was accepted.
        let link = match slot.take() {
            Some(link) if link.channel.status().connected() => link,
            _ => Self::link(&self.settings).await?,
        };
        link.channel
            .basic_publish(
                self.settings.notifications_exchange.as_str().into(),
                notification_id.into(),
                BasicPublishOptions::default(),
                &body,
                BasicProperties::default().with_delivery_mode(2), // persistent
            )
            .await?
            .await?; // wait for broker confirm
        *slot = Some(link);

        Ok(())
    }
}
