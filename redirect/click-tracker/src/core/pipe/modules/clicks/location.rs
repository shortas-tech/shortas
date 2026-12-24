use anyhow::Result;

use crate::{
    adapters::LocationDetectorType,
    core::{TrackingPipeContext, location::LocationDetector, tracking_pipe::TrackingModule},
};

#[derive(Clone)]
pub struct EnrichLocationModule {
    location_detector: LocationDetectorType,
}

#[async_trait::async_trait()]
impl TrackingModule for EnrichLocationModule {
    async fn execute(&mut self, context: &mut TrackingPipeContext) -> Result<()> {
        if let Some(ip) = context.hit.ip {
            context.client_location = self.location_detector.detect(&ip);

            // Log module execution for debug routes
            if let Some(ref trace) = context.hit.trace {
                let location = context.client_location.as_ref();
                tracing::warn!(
                    trace_id = %trace.trace_id,
                    route_id = %context.hit.route.as_ref().and_then(|r| r.id.as_ref()).map(|s| s.as_str()).unwrap_or(""),
                    service = "click-tracker",
                    step = "LocationModule",
                    country = %location.and_then(|l| l.country.as_ref()).map_or("unknown", |c| c.iso_code.as_str()),
                    city = %location.and_then(|l| l.city.as_deref()).unwrap_or("unknown"),
                    "Debug trace: location module executed"
                );
            }
        }

        Ok(())
    }
}

impl EnrichLocationModule {
    pub fn new(location_detector: LocationDetectorType) -> Self {
        Self { location_detector }
    }
}
