use anyhow::{Context, Result};

use crate::{
    core::{HitData, TrackingPipeContext, aggs::ClickAggsRegistrar, tracking_pipe::TrackingModule},
    metrics::CLICKS,
};

/// Publishes a batch, and returns once every click of it is confirmed.
pub struct AggregateModule {
    click_aggs_registrar: Box<dyn ClickAggsRegistrar>,
}

#[async_trait::async_trait]
impl TrackingModule for AggregateModule {
    async fn execute(&self, clicks: &mut Vec<TrackingPipeContext>) -> Result<()> {
        let (mut published, mut ignored) = (0, 0);
        for click in clicks {
            if !matches!(click.hit.data, HitData::Click(_)) {
                ignored += 1;
                continue;
            }
            let Some(message) = click.message.take() else {
                CLICKS.with_label_values(&["skipped"]).inc();
                tracing::error!(click_id = click.hit.id, "Skipping a click without a message");
                continue;
            };
            if self.click_aggs_registrar.register(click.hit.id.clone(), message).await.context("publishing a click failed")? {
                published += 1;
            }
        }
        self.click_aggs_registrar.flush().await.context("publishing clicks failed")?;
        CLICKS.with_label_values(&["published"]).inc_by(published);
        CLICKS.with_label_values(&["ignored"]).inc_by(ignored);
        Ok(())
    }
}

impl AggregateModule {
    pub fn new(click_aggs_registrar: impl ClickAggsRegistrar + 'static) -> Self {
        Self { click_aggs_registrar: Box::new(click_aggs_registrar) }
    }
}
