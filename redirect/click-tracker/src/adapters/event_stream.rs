//! Publishes enriched clicks to NATS or Kinesis.

use std::time::Duration;

use anyhow::{Result, bail};
use shortas_stream::{
    EventStream, Events, Producer,
    producer::{LINGER, MAX_RECORD_BYTES},
};
use tokio_util::sync::CancellationToken;

use crate::{
    core::{ClickStreamItem, aggs::ClickAggsRegistrar},
    metrics::{CLICKS, PUBLISH_RETRIES},
};

const QUEUE_SIZE: usize = 1_000;
/// Longest a batch may still take to be confirmed once stopping.
const STOP_GRACE: Duration = Duration::from_secs(5);

/// `register` queues a click; `flush` returns once every queued click is
/// confirmed. Clicks are sent again until then.
#[derive(Clone)]
pub struct StreamClickAggsRegistrar {
    producer: Producer,
    token: CancellationToken,
}

impl StreamClickAggsRegistrar {
    pub async fn new(stream: &EventStream, token: CancellationToken) -> Result<Self> {
        let retries = PUBLISH_RETRIES.clone();
        Ok(Self {
            producer: Producer::new(stream, Events::Clicks, QUEUE_SIZE, LINGER, retries).await?,
            token,
        })
    }
}

#[async_trait::async_trait()]
impl ClickAggsRegistrar for StreamClickAggsRegistrar {
    async fn register(&self, click: ClickStreamItem) -> Result<()> {
        let record = serde_json::to_vec(&click)?;
        if click.id.len() + record.len() > MAX_RECORD_BYTES {
            // The stream would refuse it every time, and with it every later click.
            CLICKS.with_label_values(&["too_large"]).inc();
            tracing::error!(click_id = click.id, bytes = record.len(), "Skipping a click that is too large to publish");
            return Ok(());
        }
        // Waits while the queue is full, such as during an outage.
        tokio::select! {
            registered = self.producer.register(click.id, record) => registered,
            _ = async { self.token.cancelled().await; tokio::time::sleep(STOP_GRACE).await } => {
                bail!("stopped before the click was published")
            }
        }
    }

    async fn flush(&self) -> Result<()> {
        self.producer.flush(&self.token, STOP_GRACE).await
    }
}
