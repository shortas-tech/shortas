use std::net::IpAddr;

use chrono::serde::ts_milliseconds;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize, Eq, Hash, PartialEq)]
pub struct Session {
    #[serde(with = "ts_milliseconds")]
    pub first: DateTime<Utc>,
    /// Clicks so far. 1 is the click that started the session.
    pub count: u128,
}

/// A click of a visitor, who is an address on a link.
#[derive(Clone, Debug, PartialEq)]
pub struct Visit {
    pub route_id: String,
    pub ip: IpAddr,
    pub time: DateTime<Utc>,
}

#[async_trait::async_trait]
pub trait SessionDetector: Send + Sync {
    /// The session of each visit, in the same order. The visits are counted in
    /// that order. `None` while sessions are unavailable.
    async fn detect(&self, visits: &[Visit]) -> Vec<Option<Session>>;
}
