use std::time::Duration;

use anyhow::Result;
use tokio::sync::mpsc;

use crate::{
    core::hits_register::{HitRegistrar, CLICKS_DROPPED, CLICK_QUEUE_SIZE},
    model::Hit,
};

use super::{producer::FluvioProducer, settings::HitStreamConfig};

const SEND_TIMEOUT: Duration = Duration::from_secs(10);
const RETRY_DELAY: Duration = Duration::from_secs(1);

/// Sends clicks in the background, so redirects never wait for the stream.
#[derive(Clone)]
pub struct FluvioHitRegistrar {
    queue: mpsc::Sender<Vec<u8>>,
}

impl FluvioHitRegistrar {
    pub fn new(settings: &HitStreamConfig) -> Self {
        // Registered now, so the counter reads 0 before anything is dropped.
        lazy_static::initialize(&CLICKS_DROPPED);
        let producer = FluvioProducer::new(settings);
        let (queue, mut records) = mpsc::channel::<Vec<u8>>(CLICK_QUEUE_SIZE);

        tokio::spawn(async move {
            while let Some(record) = records.recv().await {
                while let Err(e) = producer.send(record.clone(), false, SEND_TIMEOUT).await {
                    tracing::error!(error = %e, queued = records.len(), "Failed to send a click");
                    tokio::time::sleep(RETRY_DELAY).await;
                }
            }
        });

        Self { queue }
    }
}

#[async_trait::async_trait()]
impl HitRegistrar for FluvioHitRegistrar {
    async fn register(&self, hit: &Hit) -> Result<()> {
        self.queue.try_send(serde_json::to_vec(hit)?).map_err(|_| {
            CLICKS_DROPPED.inc();
            anyhow::anyhow!("the click queue is full")
        })
    }
}
