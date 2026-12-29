use crate::{
    adapters::LocationDetectorType,
    core::{TrackingPipeContext, location::LocationDetector, tracking_pipe::EnrichModule},
};

pub struct EnrichLocationModule {
    location_detector: LocationDetectorType,
}

impl EnrichModule for EnrichLocationModule {
    fn name(&self) -> &'static str {
        "location"
    }

    fn enrich(&self, clicks: &mut [TrackingPipeContext]) {
        for click in clicks {
            self.locate(click);
        }
    }

    fn clear(&self, click: &mut TrackingPipeContext) {
        click.client_location = None;
    }
}

impl EnrichLocationModule {
    pub fn new(location_detector: LocationDetectorType) -> Self {
        Self { location_detector }
    }

    fn locate(&self, context: &mut TrackingPipeContext) {
        let Some(ip) = context.hit.ip else { return };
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
}
