use std::sync::{
    Arc, LazyLock, Mutex,
    atomic::{AtomicBool, AtomicUsize, Ordering},
};

use anyhow::{Result, bail};
use serde_json::json;
use shortas_stream::{Counters, Handler, Record};

use super::Tracker;
use crate::{
    adapters::{
        LocationDetectorType, UserAgentDetectorType,
        geo_ip::{geo_ip_location_detector::GeoIPLocationDetector, settings::GeoIP},
        uaparser::user_agent_detector::UAParserUserAgentDetector,
    },
    core::{
        ClickStreamItem, Country, Location, TrackingPipeContext,
        aggs::ClickAggsRegistrar,
        pipe::{
            in_parts::InParts,
            modules::clicks::{
                aggregate::AggregateModule, location::EnrichLocationModule,
                message::MessageModule, session::EnrichSessionModule, user_agent::EnrichUserAgentModule,
            },
        },
        session::{Session, SessionDetector, Visit},
        tracking_pipe::{EnrichModule, TrackingModule},
    },
    metrics::{CLICKS, MODULE_ERRORS, SESSIONS},
};

const IPHONE: &str = "Mozilla/5.0 (iPhone; CPU iPhone OS 17_2 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/17.2 Mobile/15E148 Safari/604.1";

/// Keeps what is published, unless it refuses it.
#[derive(Clone, Default)]
struct Stream {
    queued: Arc<Mutex<Vec<ClickStreamItem>>>,
    published: Arc<Mutex<Vec<ClickStreamItem>>>,
    refuses: Arc<AtomicBool>,
}

#[async_trait::async_trait]
impl ClickAggsRegistrar for Stream {
    async fn register(&self, id: String, message: Vec<u8>) -> Result<bool> {
        let click: ClickStreamItem = serde_json::from_slice(&message)?;
        assert_eq!(click.id, id);
        self.queued.lock().unwrap().push(click);
        Ok(true)
    }

    async fn flush(&self) -> Result<()> {
        let mut queued = std::mem::take(&mut *self.queued.lock().unwrap());
        if self.refuses.load(Ordering::Relaxed) {
            bail!("refused");
        }
        self.published.lock().unwrap().append(&mut queued);
        Ok(())
    }
}

impl Stream {
    fn ids(&self) -> Vec<String> {
        self.published.lock().unwrap().iter().map(|click| click.id.clone()).collect()
    }
}

/// Every visit starts a session, or none has one.
#[derive(Clone, Default)]
struct Sessions {
    unavailable: bool,
    calls: Arc<AtomicUsize>,
}

#[async_trait::async_trait]
impl SessionDetector for Sessions {
    async fn detect(&self, visits: &[Visit]) -> Vec<Option<Session>> {
        self.calls.fetch_add(1, Ordering::Relaxed);
        visits.iter().map(|visit| (!self.unavailable).then_some(Session { first: visit.time, count: 1 })).collect()
    }
}

/// Places every click in Germany, and crashes on those it is told to, after
/// it has filled something in.
struct Places {
    name: &'static str,
    crashes_on: Vec<String>,
}

impl EnrichModule for Places {
    fn name(&self) -> &'static str {
        self.name
    }

    fn enrich(&self, clicks: &mut [TrackingPipeContext]) {
        for click in clicks {
            click.client_location =
                Some(Location { country: Some(Country { iso_code: "de".into() }), city: None });
            assert!(!self.crashes_on.contains(&click.hit.id), "crashed");
        }
    }

    fn clear(&self, click: &mut TrackingPipeContext) {
        click.client_location = None;
    }
}

fn tracker(workers: usize, places: impl EnrichModule + 'static, sessions: Sessions, stream: &Stream) -> Tracker {
    // Shared, because it remembers the browsers it has parsed.
    static DETECTOR: LazyLock<UAParserUserAgentDetector> =
        LazyLock::new(|| UAParserUserAgentDetector::new("../data/ua-parser/regexes.yaml"));
    let user_agent = EnrichUserAgentModule::new(UserAgentDetectorType::UAParser(DETECTOR.clone()));
    Tracker::new(
        vec![
            Box::new(EnrichSessionModule::new(sessions)),
            Box::new(InParts::new(vec![Box::new(places), Box::new(user_agent), Box::new(MessageModule)], workers)),
            Box::new(AggregateModule::new(stream.clone())),
        ],
        Counters::unregistered("test").unwrap(),
    )
}

fn places(name: &'static str, crashes_on: &[usize]) -> Places {
    Places { name, crashes_on: crashes_on.iter().map(ToString::to_string).collect() }
}

fn hit(id: usize) -> serde_json::Value {
    json!({
        "id": id.to_string(), "data": {"Click": {"dest": "https://example.com"}}, "route": {"id": "link"},
        "user_agent": IPHONE, "ip": "192.0.2.1", "utc": "2026-01-01T00:00:00Z",
    })
}

fn record(hit: &serde_json::Value) -> Record {
    Record { position: String::new(), value: hit.to_string().into_bytes() }
}

fn batch(size: usize) -> Vec<Record> {
    (0..size).map(|id| record(&hit(id))).collect()
}

fn numbers(size: usize) -> Vec<String> {
    (0..size).map(|id| id.to_string()).collect()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn every_click_is_published_once_and_in_order() {
    for size in [0, 1, 2, 7, 8, 9, 63, 100, 1_000] {
        for workers in [0, 1, 2, 3, 8, 64] {
            let (stream, sessions) = (Stream::default(), Sessions::default());
            let mut tracker = tracker(workers, places("order", &[]), sessions.clone(), &stream);
            tracker.handle(&batch(size)).await.unwrap();
            assert_eq!(stream.ids(), numbers(size), "{size} clicks, {workers} workers");
            assert_eq!(sessions.calls.load(Ordering::Relaxed), 1);
        }
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_click_that_crashes_a_step_goes_on_without_it() {
    // 4 parts of 25: the start, middle and end of one, and two others.
    for (name, crashes_on) in [
        ("start", vec![0]),
        ("middle", vec![12]),
        ("end", vec![24]),
        ("several", vec![0, 1, 24, 25, 60, 99]),
        ("all", (0..100).collect()),
    ] {
        let stream = Stream::default();
        let mut tracker = tracker(4, places(name, &crashes_on), Sessions::default(), &stream);
        tracker.handle(&batch(100)).await.unwrap();

        assert_eq!(stream.ids(), numbers(100), "{name}");
        for (id, click) in stream.published.lock().unwrap().iter().enumerate() {
            let country = (!crashes_on.contains(&id)).then_some("de");
            assert_eq!(click.country.as_deref(), country, "{name}: {id}");
            // The other steps still ran for it.
            assert_eq!(click.device_family.as_deref(), Some("iPhone"));
            assert!(click.is_unique);
        }
        assert_eq!(MODULE_ERRORS.with_label_values(&[name]).get(), crashes_on.len() as u64);
    }
}

#[tokio::test]
async fn a_refusing_stream_fails_the_batch_until_it_accepts() {
    let stream = Stream::default();
    let mut tracker = tracker(2, places("refused", &[3]), Sessions::default(), &stream);
    stream.refuses.store(true, Ordering::Relaxed);
    for _ in 0..3 {
        let error = tracker.handle(&batch(10)).await.unwrap_err();
        assert!(format!("{error:#}").contains("refused"), "{error:#}");
        assert!(stream.ids().is_empty());
    }
    stream.refuses.store(false, Ordering::Relaxed);
    tracker.handle(&batch(10)).await.unwrap();
    assert_eq!(stream.ids(), numbers(10));
}

/// The only test here that reads the session metrics' change, and the only
/// one with unavailable sessions.
#[tokio::test]
async fn clicks_are_published_without_sessions() {
    let without = |field: &str, id: usize| {
        let mut hit = hit(id);
        hit[field] = serde_json::Value::Null;
        record(&hit)
    };
    let mut linkless = hit(4);
    linkless["route"]["id"] = serde_json::Value::Null;
    let records = [record(&hit(0)), without("ip", 1), without("route", 2), without("user_agent", 3), record(&linkless)];

    let unavailable = SESSIONS.with_label_values(&["unavailable"]);
    let before = unavailable.get();
    let stream = Stream::default();
    let sessions = Sessions { unavailable: true, ..Default::default() };
    let countries = GeoIP { mmdb: "../data/geo-ip/GeoLite2-Country.mmdb".into() };
    let detector = LocationDetectorType::GeoIP(GeoIPLocationDetector::new(&countries).unwrap());
    // The address is one for documentation, so it has no known place.
    tracker(2, EnrichLocationModule::new(detector), sessions, &stream).handle(&records).await.unwrap();

    assert_eq!(stream.ids(), numbers(5));
    assert!(stream.published.lock().unwrap().iter().all(|click| click.session_first.is_none() && !click.is_unique));
    // Only those with an address and a link have a session to miss.
    assert_eq!(unavailable.get() - before, 2);
}

#[tokio::test]
async fn unreadable_hits_and_events_are_left_out() {
    let mut event = hit(1);
    event["data"] = json!({"Event": {"click": "0"}});
    let unreadable = Record { position: String::new(), value: b"no hit".to_vec() };
    let stream = Stream::default();
    let mut tracker = tracker(2, places("left_out", &[]), Sessions::default(), &stream);
    tracker.handle(&[record(&hit(0)), unreadable, record(&event), record(&hit(2))]).await.unwrap();
    assert_eq!(stream.ids(), ["0", "2"]);
    assert_eq!(tracker.counters.unreadable.get(), 1);
}

/// Crashes on one click, after the message is written.
struct NoMessage;

impl EnrichModule for NoMessage {
    fn name(&self) -> &'static str {
        "no_message"
    }

    fn enrich(&self, clicks: &mut [TrackingPipeContext]) {
        MessageModule.enrich(clicks);
        assert!(clicks.iter().all(|click| click.hit.id != "3"), "crashed");
    }

    fn clear(&self, click: &mut TrackingPipeContext) {
        MessageModule.clear(click);
    }
}

#[tokio::test]
async fn a_click_without_a_message_is_skipped() {
    let skipped = CLICKS.with_label_values(&["skipped"]);
    let before = skipped.get();
    let stream = Stream::default();
    let modules: Vec<Box<dyn TrackingModule>> = vec![
        Box::new(InParts::new(vec![Box::new(NoMessage)], 2)),
        Box::new(AggregateModule::new(stream.clone())),
    ];
    Tracker::new(modules, Counters::unregistered("test").unwrap()).handle(&batch(6)).await.unwrap();
    assert_eq!(stream.ids(), ["0", "1", "2", "4", "5"]);
    assert_eq!(skipped.get() - before, 1);
}
