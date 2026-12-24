//! Enriches each batch of hits read from the stream and publishes the clicks.

use std::hash::{DefaultHasher, Hash, Hasher};

use anyhow::{Context, Result};
use shortas_stream::{Counters, Handler, Record};
use tokio::task::JoinSet;

use crate::{
    adapters::ClickAggsRegistrarType,
    core::{
        Hit, HitData, TrackingPipeContext, aggs::ClickAggsRegistrar,
        pipe::modules::clicks::ClickModules, tracking_pipe::TrackingModule,
    },
    metrics::{CLICKS, MODULE_ERRORS},
};

pub struct Tracker {
    modules: Vec<ClickModules>,
    /// Most hits tracked at the same time.
    parallelism: usize,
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
            modules,
            parallelism: parallelism.max(1),
            registrar,
            counters,
        }
    }
}

#[async_trait::async_trait]
impl Handler for Tracker {
    /// Tracks the hits of different visitors side by side, on all processors,
    /// then waits until every click is published. A click that could not be
    /// published fails the batch, so it is not committed.
    async fn handle(&mut self, records: &[Record]) -> Result<()> {
        let mut groups: Vec<Vec<Hit>> = (0..self.parallelism).map(|_| Vec::new()).collect();
        for record in records {
            match serde_json::from_slice::<Hit>(&record.value) {
                Ok(hit) => groups[group(&hit, self.parallelism)].push(hit),
                Err(e) => {
                    self.counters.unreadable.inc();
                    CLICKS.with_label_values(&["unreadable"]).inc();
                    tracing::error!(position = record.position, error = %e, "Skipping an unreadable hit");
                }
            }
        }
        // Dropped on an error, which stops the others.
        let mut tasks = JoinSet::new();
        for hits in groups.into_iter().filter(|hits| !hits.is_empty()) {
            let mut modules = self.modules.clone();
            tasks.spawn(async move { track(&mut modules, hits).await });
        }
        while let Some(tracked) = tasks.join_next().await {
            tracked.context("tracking stopped unexpectedly")??;
        }
        self.registrar.flush().await.context("publishing clicks failed")
    }
}

/// One visitor's hits on a link share a group, which tracks them in order:
/// the first one starts the session and counts as unique.
fn group(hit: &Hit, groups: usize) -> usize {
    let mut hasher = DefaultHasher::new();
    hit.route.as_ref().and_then(|route| route.id.as_ref()).hash(&mut hasher);
    hit.ip.hash(&mut hasher);
    (hasher.finish() % groups as u64) as usize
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

#[cfg(test)]
mod tests {
    use super::*;

    fn hit(route: &str, ip: &str) -> Hit {
        serde_json::from_value(serde_json::json!({
            "id": "1", "data": {"Click": {"dest": null}}, "route": {"id": route}, "user_agent": null, "ip": ip,
            "utc": "2026-01-01T00:00:00Z",
        }))
        .unwrap()
    }

    #[test]
    fn a_visitors_hits_on_a_link_stay_together() {
        for n in 0..100 {
            let ip = format!("192.0.2.{n}");
            assert_eq!(group(&hit("a", &ip), 64), group(&hit("a", &ip), 64));
        }
    }

    #[test]
    fn visitors_are_spread_over_the_groups() {
        let mut sizes = [0; 8];
        for n in 0..800 {
            sizes[group(&hit("a", &format!("10.0.{}.{}", n / 256, n % 256)), 8)] += 1;
        }
        assert!(sizes.iter().all(|size| (50..200).contains(size)), "{sizes:?}");
    }
}
