//! Fakes shared by the worker and API tests.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use anyhow::Result;
use chrono::{DateTime, Utc};
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

use crate::adapters::rabbitmq::{ResultPublisher, RouteStatusChangedMessage};
use crate::core::RouteStore;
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
pub struct RecordingPublisher(Arc<Mutex<Vec<RouteStatusChangedMessage>>>);

impl RecordingPublisher {
    /// Route id, new status and number of findings of each message.
    pub fn sent(&self) -> Vec<(String, String, usize)> {
        let sent = self.0.lock().unwrap();
        sent.iter().map(|m| (m.route_id.clone(), m.new_status.clone(), m.findings.len())).collect()
    }
}

#[async_trait::async_trait]
impl ResultPublisher for RecordingPublisher {
    async fn publish_route_status_changed(&self, message: &RouteStatusChangedMessage) {
        self.0.lock().unwrap().push(message.clone());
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
