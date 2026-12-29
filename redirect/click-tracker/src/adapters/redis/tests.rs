//! Against a Redis without data to keep, at `TEST_REDIS_URL`, and for TLS
//! against the one of `make aws-up`.

use std::{collections::HashMap, net::IpAddr, time::Duration};

use anyhow::Result;
use chrono::{DateTime, TimeDelta, Utc};
use tokio::{
    net::{TcpListener, TcpStream},
    sync::watch,
    time::{Instant, sleep},
};

use super::{session_detector::RedisSessionDetector, settings::Redis};
use crate::core::session::{SessionDetector, Visit};

const TLS_ADDRESS: &str = "rediss://:local@localhost:6390";

fn url() -> String {
    std::env::var("TEST_REDIS_URL").expect("TEST_REDIS_URL is not set")
}

async fn connect_to(host: String) -> Result<RedisSessionDetector> {
    shortas_common::install_crypto_provider();
    RedisSessionDetector::new(&Redis { host, password: String::new() }).await
}

async fn connect() -> RedisSessionDetector {
    connect_to(url()).await.expect("Redis is not running")
}

/// A link of its own for each test.
struct Link(String);

impl Link {
    fn new() -> Self {
        Self(ulid::Ulid::generate().to_string())
    }

    /// A click of `visitor`, `minutes` after noon.
    fn visit(&self, visitor: u8, minutes: i64) -> Visit {
        let noon: DateTime<Utc> = "2026-01-01T12:00:00Z".parse().unwrap();
        Visit {
            route_id: self.0.clone(),
            ip: IpAddr::from([192, 0, 2, visitor]),
            time: noon + TimeDelta::minutes(minutes),
        }
    }
}

async fn counts(detector: &RedisSessionDetector, visits: &[Visit]) -> Vec<u128> {
    let sessions = detector.detect(visits).await;
    assert_eq!(sessions.len(), visits.len());
    sessions.into_iter().map(|session| session.expect("no session").count).collect()
}

#[tokio::test]
#[ignore = "needs Redis"]
async fn a_session_ends_30_minutes_after_the_last_click() {
    let (detector, link) = (connect().await, Link::new());
    let visits = [0, 20, 45, 75, 106].map(|minutes| link.visit(1, minutes));
    // In one batch, as when catching up.
    assert_eq!(counts(&detector, &visits).await, [1, 2, 3, 4, 1]);
    // And one by one.
    let link = Link::new();
    let mut one_by_one = vec![];
    for minutes in [0, 20, 45, 75, 106] {
        one_by_one.extend(counts(&detector, &[link.visit(1, minutes)]).await);
    }
    assert_eq!(one_by_one, [1, 2, 3, 4, 1]);
}

#[tokio::test]
#[ignore = "needs Redis"]
async fn hours_apart_are_sessions_of_their_own() {
    let (detector, link) = (connect().await, Link::new());
    let visits = [-180, -120, -60].map(|minutes| link.visit(1, minutes));
    let sessions = detector.detect(&visits).await;
    for (session, visit) in sessions.into_iter().zip(&visits) {
        let session = session.unwrap();
        assert_eq!((session.first, session.count), (visit.time, 1));
    }
}

#[tokio::test]
#[ignore = "needs Redis"]
async fn visitors_and_links_have_sessions_of_their_own() {
    let (detector, link, other) = (connect().await, Link::new(), Link::new());
    let visits = [link.visit(1, 0), link.visit(2, 0), other.visit(1, 0), link.visit(1, 1), other.visit(1, 1)];
    assert_eq!(counts(&detector, &visits).await, [1, 1, 1, 2, 2]);
}

#[tokio::test]
#[ignore = "needs Redis"]
async fn an_older_click_starts_no_session() {
    let (detector, link) = (connect().await, Link::new());
    let visits = [link.visit(1, 5), link.visit(1, 4), link.visit(1, 34), link.visit(1, 6), link.visit(1, 64)];
    // The last one is within 30 minutes of 34, not of 6.
    assert_eq!(counts(&detector, &visits).await, [1, 2, 3, 4, 5]);
}

#[tokio::test]
#[ignore = "needs Redis"]
async fn a_repeated_batch_starts_the_same_sessions() {
    let (detector, link) = (connect().await, Link::new());
    let visits = [link.visit(1, 0), link.visit(2, 0), link.visit(1, 1), link.visit(3, 1)];
    for _ in 0..3 {
        let counts = counts(&detector, &visits).await;
        assert_eq!(counts.iter().map(|count| *count == 1).collect::<Vec<_>>(), [true, true, false, true]);
    }
}

#[tokio::test]
#[ignore = "needs Redis"]
async fn a_whole_batch_is_one_request() {
    let (detector, link) = (connect().await, Link::new());
    let visits: Vec<Visit> = (0..1_000).map(|n| link.visit((n % 250) as u8, n / 250)).collect();
    let mut expected: HashMap<IpAddr, u128> = HashMap::new();
    for (visit, count) in visits.iter().zip(counts(&detector, &visits).await) {
        let seen = expected.entry(visit.ip).or_default();
        *seen += 1;
        assert_eq!(count, *seen);
    }
    assert!(detector.detect(&[]).await.is_empty());
}

#[tokio::test]
#[ignore = "needs Redis"]
async fn visitors_are_remembered_for_an_hour() {
    let (detector, link) = (connect().await, Link::new());
    let visit = link.visit(1, 0);
    detector.detect(std::slice::from_ref(&visit)).await;
    let mut connection = redis::Client::open(url()).unwrap().get_multiplexed_async_connection().await.unwrap();
    let key = format!("session:{}:{}", visit.route_id, visit.ip);
    let left: i64 = redis::cmd("PTTL").arg(key).query_async(&mut connection).await.unwrap();
    assert!((3_590_000..=3_600_000).contains(&left), "{left}");
}

#[tokio::test]
#[ignore = "needs Redis"]
async fn a_forgotten_script_is_loaded_again() {
    let (detector, link) = (connect().await, Link::new());
    counts(&detector, &[link.visit(1, 0)]).await;
    let mut connection = redis::Client::open(url()).unwrap().get_multiplexed_async_connection().await.unwrap();
    let _: () = redis::cmd("SCRIPT").arg("FLUSH").query_async(&mut connection).await.unwrap();
    assert_eq!(counts(&detector, &[link.visit(1, 1)]).await, [2]);
}

#[derive(Clone, Copy, PartialEq)]
enum Line {
    Open,
    /// Connections stay open, and nothing passes, as if the server vanished.
    Silent,
    Closed,
}

/// Passes connections on to Redis. A connection that was once silent stays so,
/// as one whose server is gone.
async fn line() -> (String, watch::Sender<Line>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = format!("redis://{}", listener.local_addr().unwrap());
    let target = url().trim_start_matches("redis://").trim_end_matches('/').to_string();
    let (switch, line) = watch::channel(Line::Open);
    tokio::spawn(async move {
        loop {
            let (mut client, _) = listener.accept().await.unwrap();
            let (mut line, target) = (line.clone(), target.clone());
            tokio::spawn(async move {
                let now = *line.borrow_and_update();
                if now == Line::Open {
                    let mut server = TcpStream::connect(target).await.unwrap();
                    tokio::select! {
                        _ = tokio::io::copy_bidirectional(&mut client, &mut server) => return,
                        _ = line.changed() => {}
                    }
                }
                if *line.borrow() == Line::Silent {
                    std::future::pending::<()>().await;
                }
            });
        }
    });
    (address, switch)
}

/// Asks every 100 ms until sessions are found again.
async fn recovers(detector: &RedisSessionDetector, link: &Link) {
    let started = Instant::now();
    while detector.detect(&[link.visit(1, 0)]).await[0].is_none() {
        assert!(started.elapsed() < Duration::from_secs(10), "no sessions after {:?}", started.elapsed());
        sleep(Duration::from_millis(100)).await;
    }
}

async fn survives(broken: Line) {
    let (address, switch) = line().await;
    let (detector, link) = (connect_to(address).await.unwrap(), Link::new());
    assert_eq!(counts(&detector, &[link.visit(1, 0)]).await, [1]);

    switch.send(broken).unwrap();
    let (mut asked, mut waited, started) = (0, Duration::ZERO, Instant::now());
    while started.elapsed() < Duration::from_secs(8) {
        let begun = Instant::now();
        assert_eq!(detector.detect(&[link.visit(1, 1)]).await, [None]);
        asked += 1;
        waited += begun.elapsed();
        assert!(begun.elapsed() < Duration::from_millis(700), "waited {:?}", begun.elapsed());
        sleep(Duration::from_millis(20)).await;
    }
    // Three times half a second, a pause, and one more.
    assert!(waited < Duration::from_millis(2_500), "waited {waited:?} in {asked} batches");

    switch.send(Line::Open).unwrap();
    recovers(&detector, &link).await;
}

#[tokio::test]
#[ignore = "needs Redis"]
async fn a_silent_redis_costs_little_and_is_found_again() {
    survives(Line::Silent).await;
}

#[tokio::test]
#[ignore = "needs Redis"]
async fn a_stopped_redis_costs_little_and_is_found_again() {
    survives(Line::Closed).await;
}

/// Whether the CA of `make aws-up` is trusted depends on `SSL_CERT_FILE`.
#[tokio::test]
#[ignore = "needs Redis over TLS and its CA in SSL_CERT_FILE"]
async fn tls_sessions_are_detected() {
    let (detector, link) = (connect_to(TLS_ADDRESS.into()).await.unwrap(), Link::new());
    let visits = [link.visit(1, 0), link.visit(1, 1), link.visit(2, 1)];
    assert_eq!(counts(&detector, &visits).await, [1, 2, 1]);
}

#[tokio::test]
#[ignore = "needs Redis over TLS, without its CA in SSL_CERT_FILE"]
async fn tls_with_an_untrusted_certificate_is_refused() {
    let error = format!("{:#}", connect_to(TLS_ADDRESS.into()).await.err().expect("connected"));
    assert!(error.contains("connecting to Redis at localhost:6390 failed"), "{error}");
    assert!(error.contains("certificate"), "{error}");
    assert!(!error.contains("local@"), "{error}");
}
