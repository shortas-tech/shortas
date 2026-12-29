//! Fakes shared by the worker and API tests.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use anyhow::Result;
use chrono::{DateTime, Utc};
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

use crate::adapters::rabbitmq::{ResultPublisher, RouteStatusChangedMessage};
use crate::core::{RouteStore, CHECK_LIMIT};
use crate::model::RouteToVerify;

/// Keeps routes in memory, ordered by id.
#[derive(Clone, Default)]
pub struct MemoryRouteStore(Arc<Mutex<BTreeMap<String, RouteToVerify>>>);

impl MemoryRouteStore {
    pub fn with(routes: &[(&str, &[&str])]) -> Self {
        let store = Self::default();
        for (id, destinations) in routes {
            let destinations = destinations.iter().map(|d| d.to_string()).collect();
            let route = RouteToVerify::new(id.to_string(), format!("example.com/{id}"), destinations, None, None);
            store.0.lock().unwrap().insert(id.to_string(), route);
        }
        store
    }

    pub fn get(&self, id: &str) -> RouteToVerify {
        self.0.lock().unwrap()[id].clone()
    }

    fn change(&self, id: &str, change: impl FnOnce(&mut RouteToVerify)) -> Result<()> {
        if let Some(route) = self.0.lock().unwrap().get_mut(id) {
            change(route);
        }
        Ok(())
    }
}

#[async_trait::async_trait]
impl RouteStore for MemoryRouteStore {
    async fn store_route(&self, route: &RouteToVerify) -> Result<()> {
        self.0.lock().unwrap().insert(route.id.clone(), route.clone());
        Ok(())
    }

    async fn update_route(&self, route: &RouteToVerify) -> Result<()> {
        self.store_route(route).await
    }

    async fn delete_route(&self, id: &str) -> Result<()> {
        self.0.lock().unwrap().remove(id);
        Ok(())
    }

    async fn get_route(&self, id: &str) -> Result<Option<RouteToVerify>> {
        Ok(self.0.lock().unwrap().get(id).cloned())
    }

    async fn list_routes(&self, _: Option<&str>, _: u32, _: u32) -> Result<(Vec<RouteToVerify>, u64)> {
        let routes: Vec<_> = self.0.lock().unwrap().values().cloned().collect();
        let count = routes.len() as u64;
        Ok((routes, count))
    }

    async fn get_routes_for_verification(&self, before: DateTime<Utc>, limit: usize) -> Result<Vec<RouteToVerify>> {
        let due = |r: &&RouteToVerify| r.next_safety_check.is_none_or(|t| t <= before.timestamp_millis());
        Ok(self.0.lock().unwrap().values().filter(due).take(limit).cloned().collect())
    }

    async fn take_for_check(&self, id: &str, now: DateTime<Utc>, until: DateTime<Utc>) -> Result<Option<RouteToVerify>> {
        let mut routes = self.0.lock().unwrap();
        let due = routes.get_mut(id).filter(|r| r.next_safety_check.is_none_or(|t| t <= now.timestamp_millis()));
        Ok(due.map(|r| {
            r.next_safety_check = Some(until.timestamp_millis());
            r.clone()
        }))
    }

    async fn update_safety_check_timestamps(&self, id: &str, last: DateTime<Utc>, next: DateTime<Utc>) -> Result<()> {
        self.change(id, |r| {
            r.last_safety_check = Some(last.timestamp_millis());
            r.next_safety_check = Some(next.timestamp_millis());
        })
    }

    async fn postpone_safety_check(&self, id: &str, next: DateTime<Utc>) -> Result<()> {
        self.change(id, |r| r.next_safety_check = Some(next.timestamp_millis()))
    }

    async fn update_route_status(&self, id: &str, status: &str, reason: Option<&str>) -> Result<()> {
        self.change(id, |r| {
            r.status = status.to_string();
            r.blocked_reason = reason.map(str::to_string);
        })
    }
}

/// Keeps what was published.
#[derive(Clone, Default)]
pub struct RecordingPublisher(Arc<Mutex<Vec<RouteStatusChangedMessage>>>, Arc<Mutex<Outage>>);

#[derive(Clone, Copy, Default, PartialEq)]
pub enum Outage {
    #[default]
    None,
    /// Known before a check starts.
    Known,
    /// Noticed only when a result is published.
    Unnoticed,
}

impl RecordingPublisher {
    pub fn set(&self, outage: Outage) {
        *self.1.lock().unwrap() = outage;
    }

    /// Route id, new status and number of findings of each message.
    pub fn sent(&self) -> Vec<(String, String, usize)> {
        let sent = self.0.lock().unwrap();
        sent.iter().map(|m| (m.route_id.clone(), m.new_status.clone(), m.findings.len())).collect()
    }
}

#[async_trait::async_trait]
impl ResultPublisher for RecordingPublisher {
    async fn is_ready(&self) -> bool {
        *self.1.lock().unwrap() != Outage::Known
    }

    async fn publish_route_status_changed(&self, message: &RouteStatusChangedMessage) -> anyhow::Result<()> {
        anyhow::ensure!(*self.1.lock().unwrap() == Outage::None, "no RabbitMQ");
        self.0.lock().unwrap().push(message.clone());
        Ok(())
    }
}

/// Answers "not found" to every lookup except those set up otherwise.
pub struct SafeBrowsingMock(MockServer);

impl SafeBrowsingMock {
    pub const TEST_URL: &'static str = "http://test.example.com/malware";

    /// Working lists: the test URL is flagged.
    pub async fn ready() -> Self {
        let mock = Self::without_lists().await;
        mock.flag(Self::TEST_URL).await;
        mock
    }

    /// What the service does with an invalid API key or before its first download.
    pub async fn without_lists() -> Self {
        Self(MockServer::start().await)
    }

    pub fn uri(&self) -> String {
        self.0.uri()
    }

    pub async fn flag(&self, url: &str) {
        let body = serde_json::json!({
            "url": url,
            "matches": [{ "platform": "ANY_PLATFORM", "threat": "MALWARE", "threat_entry": "URL" }],
        });
        self.answer(url, ResponseTemplate::new(200).set_body_json(body)).await;
    }

    pub async fn fail(&self, url: &str) {
        self.answer(url, ResponseTemplate::new(500)).await;
    }

    pub async fn delay(&self, url: &str, delay: std::time::Duration) {
        self.answer(url, ResponseTemplate::new(404).set_delay(delay)).await;
    }

    async fn answer(&self, url: &str, response: ResponseTemplate) {
        Mock::given(method("GET"))
            .and(path(format!("/gglsbl/v1/lookup/{}", urlencoding::encode(url))))
            .respond_with(response)
            .mount(&self.0)
            .await;
    }
}

/// What every store must do when copies of the service take routes.
pub async fn check_taking(store: &dyn RouteStore) {
    let now = DateTime::from_timestamp_millis(Utc::now().timestamp_millis()).unwrap();
    let until = now + CHECK_LIMIT;
    for id in ["due", "never", "later"] {
        let destinations = vec!["https://example.com/".to_string()];
        store.store_route(&RouteToVerify::new(id.into(), id.into(), destinations, None, None)).await.unwrap();
    }
    store.postpone_safety_check("due", now).await.unwrap();
    store.postpone_safety_check("later", now + chrono::Duration::minutes(1)).await.unwrap();

    for id in ["due", "never"] {
        let attempts = futures::future::join_all((0..20).map(|_| store.take_for_check(id, now, until))).await;
        let taken: Vec<_> = attempts.into_iter().filter_map(|a| a.unwrap()).collect();
        assert_eq!(taken.len(), 1, "one of 20 attempts at the same time");
        assert_eq!((taken[0].id.as_str(), taken[0].next_safety_check), (id, Some(until.timestamp_millis())));
    }
    assert!(store.take_for_check("later", now, until).await.unwrap().is_none(), "isn't due");
    assert!(store.take_for_check("missing", now, until).await.unwrap().is_none());
    assert!(store.get_route("missing").await.unwrap().is_none(), "was created");

    // Its copy was killed: due again when its time is over.
    let just_before = until - chrono::Duration::milliseconds(1);
    assert!(store.take_for_check("due", just_before, until).await.unwrap().is_none());
    assert!(store.take_for_check("due", until, until + CHECK_LIMIT).await.unwrap().is_some());

    // Registered again while taken: due at once.
    let route = store.get_route("due").await.unwrap().unwrap();
    store.store_route(&RouteToVerify { next_safety_check: None, ..route }).await.unwrap();
    assert!(store.take_for_check("due", now, until).await.unwrap().is_some());
}

#[tokio::test]
async fn the_store_for_tests_takes_routes_as_the_others_do() {
    check_taking(&MemoryRouteStore::default()).await;
}
