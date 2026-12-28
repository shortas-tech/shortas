//! Connecting to RabbitMQ.

use anyhow::Context;
use lapin::{Connection, ConnectionProperties};
use std::time::Duration;

use crate::settings::RabbitMqSettings;

/// How long consumers wait before they connect again.
pub const RECONNECT_DELAY: Duration = Duration::from_secs(5);

const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);

/// Connects once. A lost connection does not come back by itself.
pub async fn connect(settings: &RabbitMqSettings) -> anyhow::Result<Connection> {
    tokio::time::timeout(CONNECT_TIMEOUT, Connection::connect(&settings.url, ConnectionProperties::default()))
        .await
        .context("connecting to RabbitMQ timed out")?
        .context("connecting to RabbitMQ failed")
}
