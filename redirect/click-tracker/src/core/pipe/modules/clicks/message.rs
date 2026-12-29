use crate::core::{
    ClickStreamItem, Hit, HitData, Location, TrackingPipeContext, in_app::in_app_browser,
    tracking_pipe::EnrichModule,
};

/// Writes each click's message, once everything else is known. A click whose
/// message can't be written has none, and is skipped when publishing.
pub struct MessageModule;

impl EnrichModule for MessageModule {
    fn name(&self) -> &'static str {
        "message"
    }

    fn enrich(&self, clicks: &mut [TrackingPipeContext]) {
        for click in clicks {
            // An error is handled like any other crash.
            click.message = build(click).map(|item| serde_json::to_vec(&item).expect("a click can be written as JSON"));
        }
    }

    fn clear(&self, click: &mut TrackingPipeContext) {
        click.message = None;
    }
}

/// The click with everything known about it. `None` for other hits.
fn build(context: &mut TrackingPipeContext) -> Option<ClickStreamItem> {
    let HitData::Click(click) = &context.hit.data else { return None };
    let mut stream_item = new_item(&context.hit);

    if let Some(ip) = context.hit.ip {
        stream_item.ip = Some(ip.to_string());
    }

    if let Some(route) = &context.hit.route {
        stream_item.route_id = route.id.as_ref().map(|s| s.to_owned());
        stream_item.creator_id = route.creator_id.as_ref().map(|s| s.to_owned());
        stream_item.owner_id = route.owner_id.as_ref().map(|s| s.to_owned());
        stream_item.workspace_id = route.workspace_id.as_ref().map(|s| s.to_owned());
    }

    stream_item.dest = click.dest.clone();

    // Take ownership of user agent data since we don't need it after this module
    if let Some(user_agent) = context.client_ua.take() {
        stream_item.user_agent_family = Some(user_agent.family);
        stream_item.user_agent_version = user_agent.major;
    }

    if let Some(os) = context.client_os.take() {
        stream_item.os_family = Some(os.family);
        stream_item.os_version = os.major;
    }

    if let Some(device) = context.client_device.take() {
        stream_item.device_brand = device.brand;
        stream_item.device_family = Some(device.family);
        stream_item.device_model = device.model;

        stream_item.is_bot = context.spider;
    }

    set_location(&mut stream_item, context.client_location.take());

    if let Some(session) = &context.session {
        stream_item.session_clicks = Some(session.count);
        stream_item.session_first = Some(session.first);
        stream_item.is_unique = session.count == 1;
    }

    stream_item.is_trackable = context.hit.trackable;
    stream_item.referrer_host = context.hit.referrer_host.take();
    stream_item.variant = context.hit.variant.take();
    stream_item.in_app = Some(
        in_app_browser(context.hit.user_agent.as_deref().unwrap_or("")).to_string(),
    );

    // Propagate trace data from click-router
    stream_item.trace = context.hit.trace.clone();

    // Log trace event and stream_item JSON for debug routes
    if let Some(ref trace) = stream_item.trace {
        if let Ok(stream_item_json) = serde_json::to_string(&stream_item) {
            tracing::warn!(
                trace_id = %trace.trace_id,
                route_id = %stream_item.route_id.as_deref().unwrap_or(""),
                service = "click-tracker",
                step = "AggregateModule",
                total_ms = %trace.total_ms,
                stream_item = %stream_item_json,
                "Debug trace: sending to click-aggregator"
            );
        }
    }

    Some(stream_item)
}

/// A click happened when the visitor opened the link, however late it is
/// tracked. Conversions are matched against that time.
fn new_item(hit: &Hit) -> ClickStreamItem {
    ClickStreamItem {
        id: hit.id.clone(),
        created: hit.utc,
        ..Default::default()
    }
}

/// Unknown parts stay `None`, which is stored as unknown.
fn set_location(item: &mut ClickStreamItem, location: Option<Location>) {
    let Location { country, city } = location.unwrap_or_default();
    item.country = country.map(|country| country.iso_code);
    item.location = city;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::Country;

    fn stored(location: Option<Location>) -> (Option<String>, Option<String>) {
        let mut item = ClickStreamItem::default();
        set_location(&mut item, location);
        assert_eq!(item.continent, None);
        (item.country, item.location)
    }

    fn germany() -> Option<Country> {
        Some(Country {
            iso_code: "de".to_string(),
        })
    }

    #[test]
    fn a_click_keeps_the_time_the_visitor_clicked() {
        let hit: Hit = serde_json::from_str(
            r#"{"id":"1","data":{"Click":{"dest":null}},"route":null,"user_agent":null,"ip":null,
                "utc":"2026-01-01T00:00:00.123Z"}"#,
        )
        .unwrap();
        assert_eq!(new_item(&hit).created.to_rfc3339(), "2026-01-01T00:00:00.123+00:00");
    }

    #[test]
    fn known_parts_of_the_place_reach_the_click() {
        let berlin = Location {
            country: germany(),
            city: Some("Berlin".to_string()),
        };
        assert_eq!(stored(Some(berlin)), (Some("de".to_string()), Some("Berlin".to_string())));

        let country_only = Location {
            country: germany(),
            city: None,
        };
        assert_eq!(stored(Some(country_only)), (Some("de".to_string()), None));
    }

    #[test]
    fn an_unknown_place_leaves_the_click_without_one() {
        assert_eq!(stored(None), (None, None));
    }
}
