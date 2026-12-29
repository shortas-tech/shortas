use anyhow::Result;
use kafka::{
    client::RequiredAcks,
    producer::{Producer, Record},
};
use settings::ClickAggsConfig;
use std::{sync::Arc, time::Duration};
use tokio::sync::Mutex;


use crate::core::aggs::ClickAggsRegistrar;

pub mod settings;

#[derive(Clone)]
pub struct KafkaClickAggsRegistrar {
    settings: ClickAggsConfig,
    producer: Arc<Mutex<Producer>>,
}

impl KafkaClickAggsRegistrar {
    pub fn new(settings: ClickAggsConfig) -> Self {
        let producer = Producer::from_hosts(settings.hosts.clone())
            .with_ack_timeout(Duration::from_secs(settings.ack_timeout_secs))
            .with_required_acks(RequiredAcks::One)
            .create()
            .unwrap();

        Self {
            producer: Arc::new(Mutex::new(producer)),
            settings,
        }
    }
}

#[async_trait::async_trait()]
impl ClickAggsRegistrar for KafkaClickAggsRegistrar {
    async fn register(&self, _id: String, message: Vec<u8>) -> Result<bool> {
        let record = Record::from_value(
            self.settings.topic.as_str(),
            message,
        );

        self.producer.lock().await.send(&record)?;

        Ok(true)
    }
}
