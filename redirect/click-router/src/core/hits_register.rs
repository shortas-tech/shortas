use std::time::Duration;

use crate::model::Hit;
use anyhow::Result;
use lazy_static::lazy_static;
use prometheus::{register_int_counter, IntCounter};

/// Clicks kept while the stream is unavailable: 10 seconds of 10,000 a second,
/// about 100 MB. NATS needs up to 9 seconds when it loses a server.
pub const CLICK_QUEUE_SIZE: usize = 100_000;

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

    /// Waits until the clicks registered so far are published, for at most
    /// `limit`. Returns how many are not known to be. For the end of the
    /// process, when no more are registered.
    async fn finish(&self, limit: Duration) -> usize;
}
