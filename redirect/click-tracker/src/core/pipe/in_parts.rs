use std::sync::Arc;

use anyhow::{Context, Result};

use super::crash::catch;
use crate::{
    core::{
        TrackingPipeContext,
        tracking_pipe::{EnrichModule, TrackingModule},
    },
    metrics::MODULE_ERRORS,
};

/// Splits each batch evenly among workers, on all processors. Each takes its
/// part through all `modules`.
pub struct InParts {
    modules: Arc<[Box<dyn EnrichModule>]>,
    workers: usize,
}

impl InParts {
    pub fn new(modules: Vec<Box<dyn EnrichModule>>, workers: usize) -> Self {
        Self { modules: modules.into(), workers: workers.max(1) }
    }
}

#[async_trait::async_trait]
impl TrackingModule for InParts {
    /// Keeps the order of the clicks.
    async fn execute(&self, clicks: &mut Vec<TrackingPipeContext>) -> Result<()> {
        let size = clicks.len().div_ceil(self.workers).max(1);
        let mut rest = std::mem::take(clicks).into_iter();
        clicks.reserve(rest.len());
        let mut parts = Vec::with_capacity(self.workers);
        while rest.len() > 0 {
            let mut part: Vec<_> = rest.by_ref().take(size).collect();
            let modules = self.modules.clone();
            parts.push(tokio::spawn(async move {
                for module in modules.iter() {
                    enrich(module.as_ref(), &mut part);
                }
                part
            }));
        }
        for part in parts {
            clicks.extend(part.await.context("enriching clicks stopped unexpectedly")?);
        }
        Ok(())
    }
}

/// A click that crashes the module goes on without what it adds.
fn enrich(module: &dyn EnrichModule, clicks: &mut [TrackingPipeContext]) {
    if catch(|| module.enrich(clicks)).is_some() {
        return;
    }
    for click in clicks {
        module.clear(click);
        if catch(|| module.enrich(std::slice::from_mut(click))).is_none() {
            module.clear(click);
            MODULE_ERRORS.with_label_values(&[module.name()]).inc();
            tracing::error!(module = module.name(), click_id = click.hit.id, "A click crashed a step, and goes on without it");
        }
    }
}
