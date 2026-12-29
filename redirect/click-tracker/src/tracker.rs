//! Enriches each batch of hits read from the stream and publishes the clicks.

use anyhow::Result;
use shortas_stream::{Counters, Handler, Record};

use crate::{
    core::{Hit, TrackingPipeContext, tracking_pipe::TrackingModule},
    metrics::CLICKS,
};

pub struct Tracker {
    modules: Vec<Box<dyn TrackingModule>>,
    counters: Counters,
}

impl Tracker {
    /// `modules` end with the one that publishes.
    pub fn new(modules: Vec<Box<dyn TrackingModule>>, counters: Counters) -> Self {
        Self { modules, counters }
    }
}

#[async_trait::async_trait]
impl Handler for Tracker {
    /// Takes the batch through one module after another. A module that fails
    /// fails the batch, so it is not committed and is read again.
    async fn handle(&mut self, records: &[Record]) -> Result<()> {
        let mut clicks = Vec::with_capacity(records.len());
        for record in records {
            match serde_json::from_slice::<Hit>(&record.value) {
                Ok(hit) => clicks.push(TrackingPipeContext::new(hit)),
                Err(e) => {
                    self.counters.unreadable.inc();
                    CLICKS.with_label_values(&["unreadable"]).inc();
                    tracing::error!(position = record.position, error = %e, "Skipping an unreadable hit");
                }
            }
        }
        for module in &self.modules {
            module.execute(&mut clicks).await?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
