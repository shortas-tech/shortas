//! Clicks and conversions over NATS or Kinesis.

use std::time::Duration;

use anyhow::Result;
use lazy_static::lazy_static;
use prometheus::{register_int_counter, IntCounter};
use shortas_stream::{
    producer::{hashed_key, LINGER},
    EventStream, Events, Producer,
};

use crate::{
    core::{
        conversion_events::ConversionRecord,
        conversion_publisher::ConversionPublisher,
        hits_register::{HitRegistrar, CLICKS_DROPPED, CLICK_QUEUE_SIZE},
    },
    model::Hit,
};

/// Every response waits this long for other conversions to share a call.
const CONVERSION_LINGER: Duration = Duration::from_millis(5);
const CONVERSION_QUEUE_SIZE: usize = 1_000;
const ACKNOWLEDGE_TIMEOUT: Duration = Duration::from_secs(3);

lazy_static! {
    static ref CLICK_RETRIES: IntCounter = register_int_counter!(
        "clicks_publish_retries_total",
        "Batches of clicks that the stream refused in part or did not confirm, and that were sent again"
    )
    .unwrap();
    static ref CONVERSION_RETRIES: IntCounter = register_int_counter!(
        "conversions_publish_retries_total",
        "Batches of conversions that the stream refused in part or did not confirm, and that were sent again"
    )
    .unwrap();
}

/// Sends clicks in the background, so redirects never wait for the stream.
#[derive(Clone)]
pub struct StreamHitRegistrar {
    producer: Producer,
}

impl StreamHitRegistrar {
    pub async fn new(stream: &EventStream) -> Result<Self> {
        // Registered now, so the counter reads 0 before anything is dropped.
        lazy_static::initialize(&CLICKS_DROPPED);
        let retries = CLICK_RETRIES.clone();
        Ok(Self {
            producer: Producer::new(stream, Events::Hits, CLICK_QUEUE_SIZE, LINGER, retries).await?,
        })
    }
}

#[async_trait::async_trait()]
impl HitRegistrar for StreamHitRegistrar {
    async fn register(&self, hit: &Hit) -> Result<()> {
        self.producer.queue(hit_key(hit), serde_json::to_vec(hit)?).inspect_err(|_| CLICKS_DROPPED.inc())
    }

    async fn finish(&self, limit: Duration) -> usize {
        self.producer.finish(limit).await
    }
}

/// One visitor's clicks on a link stay in order, which sessions depend on.
fn hit_key(hit: &Hit) -> String {
    let route = hit.route.as_ref().and_then(|r| r.id.as_deref()).unwrap_or_default();
    let ip = hit.ip.map(|ip| ip.to_string()).unwrap_or_default();
    hashed_key(&[route, &ip])
}

pub struct StreamConversionPublisher {
    producer: Producer,
}

impl StreamConversionPublisher {
    pub async fn new(stream: &EventStream) -> Result<Self> {
        let retries = CONVERSION_RETRIES.clone();
        let events = Events::Conversions;
        Ok(Self {
            producer: Producer::new(stream, events, CONVERSION_QUEUE_SIZE, CONVERSION_LINGER, retries).await?,
        })
    }
}

#[async_trait::async_trait()]
impl ConversionPublisher for StreamConversionPublisher {
    async fn publish(&self, record: &ConversionRecord) -> Result<()> {
        // Events of one click stay in order. Refunds have no click.
        let key = hashed_key(&[record.click_id.as_deref().unwrap_or(&record.id)]);
        self.producer.send(key, serde_json::to_vec(record)?, ACKNOWLEDGE_TIMEOUT).await
    }
}

#[cfg(test)]
mod tests {
    use chrono::Utc;

    use super::*;
    use crate::model::hit::{Click, HitData, HitRoute};

    fn key(id: &str, route: &str, ip: &str) -> String {
        hit_key(&Hit {
            id,
            data: HitData::Click(&Click { dest: None }),
            route: Some(HitRoute {
                id: Some(route.into()),
                owner_id: None,
                creator_id: None,
                workspace_id: None,
            }),
            user_agent: None,
            ip: Some(ip.parse().unwrap()),
            utc: Utc::now(),
            trackable: false,
            referrer_host: None,
            variant: None,
            trace: None,
        })
    }

    #[test]
    fn a_visitors_clicks_on_a_link_share_a_key_that_hides_the_address() {
        assert_eq!(key("a", "r", "192.0.2.1"), key("b", "r", "192.0.2.1"));
        assert_ne!(key("a", "r", "192.0.2.1"), key("a", "r", "192.0.2.2"));
        assert_ne!(key("a", "r", "192.0.2.1"), key("a", "s", "192.0.2.1"));
        assert!(!key("a", "r", "192.0.2.1").contains("192.0.2.1"));
    }
}
