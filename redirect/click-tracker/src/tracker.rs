//! Enriches each batch of hits read from the stream and publishes the clicks.

use anyhow::{Context, Result};
use futures::future::try_join_all;
use shortas_stream::{Counters, Handler, Record};

use crate::{
    adapters::ClickAggsRegistrarType,
    core::{
        Hit, HitData, TrackingPipeContext, aggs::ClickAggsRegistrar,
        pipe::modules::clicks::ClickModules, tracking_pipe::TrackingModule,
    },
    metrics::{CLICKS, MODULE_ERRORS},
};

pub struct Tracker {
    /// One set of modules per concurrent worker.
    workers: Vec<Vec<ClickModules>>,
    registrar: ClickAggsRegistrarType,
    counters: Counters,
}

impl Tracker {
    /// `modules` end with the one that publishes through `registrar`.
    pub fn new(
        modules: Vec<ClickModules>,
        parallelism: usize,
        registrar: ClickAggsRegistrarType,
        counters: Counters,
    ) -> Self {
        Self {
            workers: vec![modules; parallelism.max(1)],
            registrar,
            counters,
        }
    }
}

#[async_trait::async_trait]
impl Handler for Tracker {
    /// Tracks the hits, at most one per worker at a time, then waits until
    /// every click is published. A click that could not be published fails
    /// the batch, so it is not committed.
    async fn handle(&mut self, records: &[Record]) -> Result<()> {
        let workers = self.workers.len();
        let mut groups: Vec<Vec<Hit>> = (0..workers).map(|_| Vec::new()).collect();
        for (i, record) in records.iter().enumerate() {
            match serde_json::from_slice::<Hit>(&record.value) {
                Ok(hit) => groups[i % workers].push(hit),
                Err(e) => {
                    self.counters.unreadable.inc();
                    CLICKS.with_label_values(&["unreadable"]).inc();
                    tracing::error!(position = record.position, error = %e, "Skipping an unreadable hit");
                }
            }
        }
        try_join_all(self.workers.iter_mut().zip(groups).map(|(modules, hits)| track(modules, hits))).await?;
        self.registrar.flush().await.context("publishing clicks failed")
    }
}

async fn track(modules: &mut [ClickModules], hits: Vec<Hit>) -> Result<()> {
    for hit in hits {
        let click = matches!(hit.data, HitData::Click(_));
        let mut context = TrackingPipeContext::new(hit);
        for module in modules.iter_mut() {
            if let Err(e) = module.execute(&mut context).await {
                let name = name(module);
                if name == "aggregate" {
                    return Err(e.context("publishing a click failed"));
                }
                MODULE_ERRORS.with_label_values(&[name]).inc();
                tracing::error!(module = name, error = ?e, "Module execution failed");
            }
        }
        CLICKS.with_label_values(&[if click { "published" } else { "ignored" }]).inc();
    }
    Ok(())
}

fn name(module: &ClickModules) -> &'static str {
    match module {
        ClickModules::Init(_) => "init",
        ClickModules::Location(_) => "location",
        ClickModules::Session(_) => "session",
        ClickModules::UserAgent(_) => "user_agent",
        ClickModules::Aggregate(_) => "aggregate",
    }
}
