use anyhow::{Context, Result, bail};
use fluvio::{
    Compression, Fluvio, FluvioClusterConfig, RecordKey, TopicProducer, TopicProducerConfigBuilder,
    ProduceOutput, spu::SpuSocketPool,
};
use settings::ClickAggsConfig;
use std::{
    sync::{Arc, Mutex},
    time::Duration,
};
use tokio::time::timeout;
use tokio_util::sync::CancellationToken;

use crate::{
    core::aggs::ClickAggsRegistrar,
    metrics::PUBLISH_RETRIES,
};

const SEND_TIMEOUT: Duration = Duration::from_secs(10);
const ACK_TIMEOUT: Duration = Duration::from_secs(30);
const RETRY_DELAY: Duration = Duration::from_millis(500);
const MAX_RETRY_DELAY: Duration = Duration::from_secs(30);

pub mod settings;

/// Publishes clicks in the producer's batches. `register` queues a click;
/// `flush` returns once every queued click is acknowledged, publishing again
/// the ones that failed.
#[derive(Clone)]
pub struct FluvioClickAggsRegistrar {
    producer: TopicProducer<SpuSocketPool>,
    /// Clicks sent since the last flush, with their acknowledgements.
    pending: Arc<Mutex<Vec<(Vec<u8>, ProduceOutput)>>>,
    token: CancellationToken,
}

impl FluvioClickAggsRegistrar {
    pub async fn new(settings: &ClickAggsConfig, token: CancellationToken) -> Result<Self> {
        let producer_config = TopicProducerConfigBuilder::default()
            .batch_size(settings.batch_size)
            .linger(Duration::from_millis(settings.linger_millis))
            .compression(Compression::Gzip)
            .build()
            .context("building the producer config")?;
        let fluvio = Fluvio::connect_with_config(&FluvioClusterConfig::new(&settings.host))
            .await
            .context("connecting to Fluvio")?;
        let producer = fluvio
            .topic_producer_with_config(&settings.topic, producer_config)
            .await
            .context("creating the producer")?;
        Ok(Self {
            producer,
            pending: Arc::default(),
            token,
        })
    }

    /// Queues `record`, trying again until the producer takes it. Gives up
    /// only when stopping.
    async fn send(&self, record: Vec<u8>) -> Result<()> {
        let mut delay = RETRY_DELAY;
        loop {
            let sent = timeout(SEND_TIMEOUT, self.producer.send(RecordKey::NULL, record.clone()))
                .await
                .context("publishing timed out")
                .and_then(|sent| sent.context("publishing failed"));
            match sent {
                Ok(output) => {
                    self.pending.lock().unwrap().push((record, output));
                    return Ok(());
                }
                Err(e) => self.retry_after(e, &mut delay).await?,
            }
        }
    }

    /// Counts a failed publish and waits before the next try, or fails when
    /// stopping.
    async fn retry_after(&self, error: anyhow::Error, delay: &mut Duration) -> Result<()> {
        if self.token.is_cancelled() {
            return Err(error.context("stopped before the click was published"));
        }
        PUBLISH_RETRIES.inc();
        tracing::error!(error = %format!("{error:#}"), "Publishing a click failed; trying again");
        tokio::select! {
            _ = self.token.cancelled() => {}
            _ = tokio::time::sleep(*delay) => {}
        }
        *delay = (*delay * 2).min(MAX_RETRY_DELAY);
        Ok(())
    }
}

#[async_trait::async_trait()]
impl ClickAggsRegistrar for FluvioClickAggsRegistrar {
    async fn register(&self, _id: String, message: Vec<u8>) -> Result<bool> {
        self.send(message).await?;
        Ok(true)
    }

    async fn flush(&self) -> Result<()> {
        let mut delay = RETRY_DELAY;
        loop {
            if let Err(e) = timeout(ACK_TIMEOUT, self.producer.flush())
                .await
                .context("flushing timed out")
                .and_then(|flushed| flushed.context("flushing failed"))
            {
                self.retry_after(e, &mut delay).await?;
                continue;
            }
            let pending = std::mem::take(&mut *self.pending.lock().unwrap());
            let mut failed = Vec::new();
            for (record, output) in pending {
                let acked = timeout(ACK_TIMEOUT, output.wait()).await;
                if !matches!(acked, Ok(Ok(_))) {
                    failed.push(record);
                }
            }
            if failed.is_empty() {
                return Ok(());
            }
            let count = failed.len();
            if self.token.is_cancelled() {
                bail!("stopped before {count} clicks were acknowledged");
            }
            self.retry_after(anyhow::anyhow!("{count} clicks were not acknowledged"), &mut delay)
                .await?;
            for record in failed {
                self.send(record).await?;
            }
        }
    }
}
