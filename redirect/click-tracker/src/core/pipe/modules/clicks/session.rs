use anyhow::Result;

use crate::{
    core::{
        HitData, TrackingPipeContext,
        session::{SessionDetector, Visit},
        tracking_pipe::TrackingModule,
    },
    metrics::SESSIONS,
};

/// Finds the sessions of a whole batch at once. Clicks go on without one while
/// sessions are unavailable.
pub struct EnrichSessionModule {
    session_detector: Box<dyn SessionDetector>,
}

/// `None` for a click without an address or link, and for other hits.
fn visit(click: &TrackingPipeContext) -> Option<Visit> {
    let HitData::Click(_) = click.hit.data else { return None };
    Some(Visit {
        route_id: click.hit.route.as_ref()?.id.clone()?,
        ip: click.hit.ip?,
        time: click.hit.utc,
    })
}

#[async_trait::async_trait]
impl TrackingModule for EnrichSessionModule {
    async fn execute(&self, clicks: &mut Vec<TrackingPipeContext>) -> Result<()> {
        let (clicks, visits): (Vec<_>, Vec<_>) =
            clicks.iter_mut().filter_map(|click| visit(click).map(|visit| (click, visit))).unzip();
        let sessions = self.session_detector.detect(&visits).await;

        let found = sessions.iter().flatten().count();
        SESSIONS.with_label_values(&["found"]).inc_by(found as u64);
        SESSIONS.with_label_values(&["unavailable"]).inc_by((visits.len() - found) as u64);

        for ((click, visit), session) in clicks.into_iter().zip(visits).zip(sessions) {
            // Log module execution for debug routes
            if let (Some(trace), Some(session)) = (&click.hit.trace, &session) {
                tracing::warn!(
                    trace_id = %trace.trace_id,
                    route_id = %visit.route_id,
                    service = "click-tracker",
                    step = "SessionModule",
                    session_clicks = %session.count,
                    is_unique = %(session.count == 1),
                    "Debug trace: session module executed"
                );
            }
            click.session = session;
        }
        Ok(())
    }
}

impl EnrichSessionModule {
    pub fn new(session_detector: impl SessionDetector + 'static) -> Self {
        Self { session_detector: Box::new(session_detector) }
    }
}
