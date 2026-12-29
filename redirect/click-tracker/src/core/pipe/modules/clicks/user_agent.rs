use crate::{
    adapters::UserAgentDetectorType,
    core::{TrackingPipeContext, UserAgentDetector, tracking_pipe::EnrichModule},
};
const SPIDER_DEVICE_BRAND: &'static str = "Spider";

pub struct EnrichUserAgentModule {
    user_agent_detector: UserAgentDetectorType,
}

impl EnrichModule for EnrichUserAgentModule {
    fn name(&self) -> &'static str {
        "user_agent"
    }

    fn enrich(&self, clicks: &mut [TrackingPipeContext]) {
        for click in clicks {
            self.parse(click);
        }
    }

    fn clear(&self, click: &mut TrackingPipeContext) {
        click.client_ua = None;
        click.client_os = None;
        click.client_device = None;
        click.spider = false;
    }
}

impl EnrichUserAgentModule {
    pub fn new(user_agent_detector: UserAgentDetectorType) -> Self {
        Self {
            user_agent_detector,
        }
    }

    fn parse(&self, context: &mut TrackingPipeContext) {
        if let Some(user_agent_string) = &context.hit.user_agent {
            // Parse all components at once for better performance
            let client = self.user_agent_detector.parse_client(user_agent_string);

            // Check if device is a spider before moving values
            if let Some(brand) = &client.device.brand {
                if brand == SPIDER_DEVICE_BRAND {
                    context.spider = true;
                }
            }

            // Log module execution for debug routes
            if let Some(ref trace) = context.hit.trace {
                tracing::warn!(
                    trace_id = %trace.trace_id,
                    route_id = %context.hit.route.as_ref().and_then(|r| r.id.as_ref()).map(|s| s.as_str()).unwrap_or(""),
                    service = "click-tracker",
                    step = "UserAgentModule",
                    ua_family = %client.user_agent.family,
                    os_family = %client.os.family,
                    device_family = %client.device.family,
                    is_spider = %context.spider,
                    "Debug trace: user agent module executed"
                );
            }

            // Move parsed values into context
            context.client_ua = Some(client.user_agent);
            context.client_os = Some(client.os);
            context.client_device = Some(client.device);
        }
    }
}
