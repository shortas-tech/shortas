use anyhow::Result;

use super::TrackingPipeContext;

/// A step that gets the whole batch, such as one that asks another service.
#[async_trait::async_trait]
pub trait TrackingModule: Send + Sync {
    /// An error means that the whole batch must be repeated, because something
    /// outside the clicks is unavailable. A click that fails by itself would
    /// fail every time, so it must not cause one.
    async fn execute(&self, clicks: &mut Vec<TrackingPipeContext>) -> Result<()>;
}

/// A step that only computes, and so gets parts of a batch side by side. See
/// `InParts`, which also handles a click that crashes it.
pub trait EnrichModule: Send + Sync {
    /// For logs and metrics.
    fn name(&self) -> &'static str;

    fn enrich(&self, clicks: &mut [TrackingPipeContext]);

    /// Removes what `enrich` adds to a click.
    fn clear(&self, click: &mut TrackingPipeContext);
}
