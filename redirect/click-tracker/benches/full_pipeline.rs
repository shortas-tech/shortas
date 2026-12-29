//! The tracker's work on a batch, with a session store and a stream that
//! answer at once.

use std::hint::black_box;

use anyhow::Result;
use click_tracker::{
    adapters::{
        LocationDetectorType, UserAgentDetectorType,
        geo_ip::{geo_ip_location_detector::GeoIPLocationDetector, settings::GeoIP},
        uaparser::user_agent_detector::UAParserUserAgentDetector,
    },
    core::{
        aggs::ClickAggsRegistrar,
        pipe::{
            in_parts::InParts,
            modules::clicks::{
                aggregate::AggregateModule, location::EnrichLocationModule,
                message::MessageModule, session::EnrichSessionModule, user_agent::EnrichUserAgentModule,
            },
        },
        session::{Session, SessionDetector, Visit},
    },
    tracker::Tracker,
};
use criterion::{BenchmarkId, Criterion, Throughput, criterion_group, criterion_main};
use serde_json::json;
use shortas_stream::{Counters, Handler, Record};

struct Sessions;

#[async_trait::async_trait]
impl SessionDetector for Sessions {
    async fn detect(&self, visits: &[Visit]) -> Vec<Option<Session>> {
        visits.iter().map(|visit| Some(Session { first: visit.time, count: 1 })).collect()
    }
}

struct Stream;

#[async_trait::async_trait]
impl ClickAggsRegistrar for Stream {
    async fn register(&self, _id: String, message: Vec<u8>) -> Result<bool> {
        black_box(message);
        Ok(true)
    }
}

fn tracker(workers: usize) -> Tracker {
    let places = GeoIP { mmdb: "../data/geo-ip/GeoLite2-Country.mmdb".into() };
    let location = LocationDetectorType::GeoIP(GeoIPLocationDetector::new(&places).unwrap());
    let user_agent =
        UserAgentDetectorType::UAParser(UAParserUserAgentDetector::new("../data/ua-parser/regexes.yaml"));
    Tracker::new(
        vec![
            Box::new(EnrichSessionModule::new(Sessions)),
            Box::new(InParts::new(
                vec![
                    Box::new(EnrichLocationModule::new(location)),
                    Box::new(EnrichUserAgentModule::new(user_agent)),
                    Box::new(MessageModule),
                ],
                workers,
            )),
            Box::new(AggregateModule::new(Stream)),
        ],
        Counters::unregistered("bench").unwrap(),
    )
}

/// Clicks of 200 different browsers.
fn batch(size: usize) -> Vec<Record> {
    (0..size)
        .map(|n| {
            let hit = json!({
                "id": format!("01HF8X9YQ7ZQXJ8P4WTXP6J{n:03}"),
                "data": {"Click": {"dest": "https://example.com"}},
                "route": {"id": format!("route_{}", n % 10), "creator_id": "creator", "owner_id": "owner", "workspace_id": "workspace"},
                "user_agent": format!("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/{}.0.0.0 Safari/537.36", n % 200),
                "ip": format!("81.2.{}.{}", n / 256, n % 256),
                "utc": "2026-01-01T00:00:00Z",
            });
            Record { position: String::new(), value: hit.to_string().into_bytes() }
        })
        .collect()
}

fn bench_batches(c: &mut Criterion) {
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let processors = std::thread::available_parallelism().map_or(1, Into::into);
    let mut group = c.benchmark_group("batch");
    for workers in [1, processors] {
        let mut tracker = tracker(workers);
        for size in [1, 100, 1_000] {
            let records = batch(size);
            group.throughput(Throughput::Elements(size as u64));
            group.bench_function(BenchmarkId::new(format!("{workers}_workers"), size), |b| {
                b.iter(|| runtime.block_on(tracker.handle(&records)).unwrap());
            });
        }
    }
    group.finish();
}

criterion_group!(benches, bench_batches);
criterion_main!(benches);
