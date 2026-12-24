use crate::model::Hit;
use anyhow::Result;
use lazy_static::lazy_static;
use prometheus::{register_int_counter, IntCounter};

/// Clicks kept while the stream is unavailable.
pub const CLICK_QUEUE_SIZE: usize = 20_000;

lazy_static! {
    pub static ref CLICKS_DROPPED: IntCounter = register_int_counter!(
        "clicks_dropped_total",
        "Clicks dropped because the queue to the event stream was full"
    )
    .unwrap();
}

#[async_trait::async_trait()]
pub trait HitRegistrar {
    async fn register(&self, hit: &Hit) -> Result<()>;
}
