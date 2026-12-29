use std::{
    collections::VecDeque,
    sync::{Arc, Mutex},
    time::Duration,
};

use anyhow::Result;
use fluvio::ProduceOutput;
use tokio::{
    sync::mpsc,
    time::{timeout_at, Instant},
};
use tokio_util::task::{task_tracker::TaskTrackerToken, TaskTracker};

use crate::{
    core::hits_register::{HitRegistrar, CLICKS_DROPPED, CLICK_QUEUE_SIZE},
    model::Hit,
};

use super::{producer::FluvioProducer, settings::HitStreamConfig};

const SEND_TIMEOUT: Duration = Duration::from_secs(10);
const RETRY_DELAY: Duration = Duration::from_secs(1);
/// How long a sent click is remembered, for `finish` to wait for it. Longer
/// than Fluvio needs to acknowledge it.
const REMEMBERED: Duration = Duration::from_secs(10);

/// Sends clicks in the background, so redirects never wait for the stream.
#[derive(Clone)]
pub struct FluvioHitRegistrar {
    queue: mpsc::Sender<(Vec<u8>, TaskTrackerToken)>,
    producer: FluvioProducer,
    /// Counts the clicks that Fluvio's client hasn't taken yet.
    queued: TaskTracker,
    /// Clicks it took lately, which may still wait in a batch.
    sent: Arc<Mutex<VecDeque<(Instant, ProduceOutput)>>>,
}

impl FluvioHitRegistrar {
    pub fn new(settings: &HitStreamConfig) -> Self {
        // Registered now, so the counter reads 0 before anything is dropped.
        lazy_static::initialize(&CLICKS_DROPPED);
        let (queue, mut records) = mpsc::channel::<(Vec<u8>, TaskTrackerToken)>(CLICK_QUEUE_SIZE);
        let registrar = Self {
            queue,
            producer: FluvioProducer::new(settings),
            queued: TaskTracker::new(),
            sent: Arc::default(),
        };

        let producer = registrar.producer.clone();
        let sent = registrar.sent.clone();
        tokio::spawn(async move {
            while let Some((record, _queued)) = records.recv().await {
                let output = loop {
                    match producer.queue(record.clone(), SEND_TIMEOUT).await {
                        Ok(output) => break output,
                        Err(e) => {
                            tracing::error!(error = %e, queued = records.len(), "Failed to send a click");
                            tokio::time::sleep(RETRY_DELAY).await;
                        }
                    }
                };
                remember(&mut sent.lock().unwrap(), output);
            }
        });

        registrar
    }
}

/// Adds a click, and forgets those that are old or too many.
fn remember(sent: &mut VecDeque<(Instant, ProduceOutput)>, output: ProduceOutput) {
    let now = Instant::now();
    while sent.len() >= CLICK_QUEUE_SIZE || sent.front().is_some_and(|(at, _)| now - *at > REMEMBERED) {
        sent.pop_front();
    }
    sent.push_back((now, output));
}

#[async_trait::async_trait()]
impl HitRegistrar for FluvioHitRegistrar {
    async fn register(&self, hit: &Hit) -> Result<()> {
        let record = (serde_json::to_vec(hit)?, self.queued.token());
        self.queue.try_send(record).map_err(|_| {
            CLICKS_DROPPED.inc();
            anyhow::anyhow!("the click queue is full")
        })
    }

    async fn finish(&self, limit: Duration) -> usize {
        let deadline = Instant::now() + limit;
        self.queued.close();
        let _ = timeout_at(deadline, self.queued.wait()).await;
        if let Ok(Err(e)) = timeout_at(deadline, self.producer.flush()).await {
            tracing::error!(error = %e, "Failed to send the last clicks");
        }

        let sent = std::mem::take(&mut *self.sent.lock().unwrap());
        let mut lost = self.queued.len();
        for (_, output) in sent {
            // After the deadline, this still sees those already acknowledged.
            if !matches!(timeout_at(deadline, output.wait()).await, Ok(Ok(_))) {
                lost += 1;
            }
        }
        lost
    }
}

#[cfg(test)]
mod tests {
    use chrono::Utc;
    use fluvio::{metadata::topic::TopicSpec, Fluvio, FluvioClusterConfig};

    use super::*;
    use crate::model::hit::{Click, HitData};

    fn registrar(host: &str, topic: &str) -> FluvioHitRegistrar {
        FluvioHitRegistrar::new(&HitStreamConfig {
            host: host.into(),
            topic: topic.into(),
            batch_size: 524_288,
            linger: 100,
        })
    }

    async fn fill(registrar: &FluvioHitRegistrar, count: usize) {
        for i in 0..count {
            let hit = Hit {
                id: &i.to_string(),
                data: HitData::Click(&Click { dest: None }),
                route: None,
                user_agent: None,
                ip: None,
                utc: Utc::now(),
                trackable: false,
                referrer_host: None,
                variant: None,
                trace: None,
            };
            registrar.register(&hit).await.unwrap();
        }
    }

    #[tokio::test]
    async fn finishing_without_a_stream_ends_in_time_and_counts_the_clicks() {
        let registrar = registrar("127.0.0.1:1", "clicks");
        fill(&registrar, 500).await;
        let started = Instant::now();
        assert_eq!(registrar.finish(Duration::from_secs(2)).await, 500);
        let took = started.elapsed();
        assert!(took >= Duration::from_secs(2) && took < Duration::from_millis(2_500), "{took:?}");
    }

    /// In the local stack, the test must run inside its network, with
    /// `FLUVIO_HOST=sc:9003`.
    #[tokio::test]
    #[ignore = "needs Fluvio"]
    async fn finishing_empties_a_full_queue() {
        let host = std::env::var("FLUVIO_HOST").unwrap_or_else(|_| "sc:9003".into());
        let topic = format!("test-finish-{}", uuid::Uuid::new_v4().simple());
        let fluvio = Fluvio::connect_with_config(&FluvioClusterConfig::new(host.clone())).await.unwrap();
        let admin = fluvio.admin().await;
        admin.create(topic.clone(), false, TopicSpec::new_computed(1, 1, None)).await.unwrap();
        // The topic takes a moment to get its partition.
        tokio::time::sleep(Duration::from_secs(3)).await;

        let registrar = registrar(&host, &topic);
        fill(&registrar, CLICK_QUEUE_SIZE).await;
        let lost = registrar.finish(Duration::from_secs(4)).await;
        admin.delete::<TopicSpec>(topic).await.unwrap();
        assert_eq!(lost, 0);
    }
}
