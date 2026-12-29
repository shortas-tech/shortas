//! Tracker metrics. The reader's own counters are `tracker_stream_*` and
//! `tracker_unreadable_total`.

use lazy_static::lazy_static;
use prometheus::{
    IntCounter, IntCounterVec, IntGauge, register_int_counter, register_int_counter_vec,
    register_int_gauge,
};

lazy_static! {
    /// Hits read, by outcome: `published` (a click, sent on), `ignored`
    /// (not a click), `unreadable`, `too_large` for the stream, or `skipped`,
    /// when its message can't be written.
    pub static ref CLICKS: IntCounterVec = register_int_counter_vec!(
        "tracker_clicks_total",
        "Hits read from the stream, by outcome",
        &["outcome"]
    )
    .unwrap();
    pub static ref PUBLISH_RETRIES: IntCounter = register_int_counter!(
        "tracker_publish_retries_total",
        "Clicks whose publishing failed and was tried again"
    )
    .unwrap();
    /// Clicks that crashed a step. They are still published, without it, but
    /// for `message`, which skips them.
    pub static ref MODULE_ERRORS: IntCounterVec = register_int_counter_vec!(
        "tracker_module_errors_total",
        "Clicks that crashed an enrichment step, by module",
        &["module"]
    )
    .unwrap();
    /// Clicks with an address and a link, by outcome: `found`, or
    /// `unavailable` for those recorded without a session.
    pub static ref SESSIONS: IntCounterVec = register_int_counter_vec!(
        "tracker_sessions_total",
        "Clicks whose session was looked up, by outcome",
        &["outcome"]
    )
    .unwrap();
    pub static ref SESSION_STORE_PAUSED: IntGauge = register_int_gauge!(
        "tracker_session_store_paused",
        "1 while sessions are not looked up, after repeated failures"
    )
    .unwrap();
}

/// Registers the metrics, so they read 0 before anything happens.
pub fn init() {
    for outcome in ["published", "ignored", "unreadable", "too_large", "skipped"] {
        CLICKS.with_label_values(&[outcome]);
    }
    lazy_static::initialize(&PUBLISH_RETRIES);
    for module in ["location", "user_agent", "message"] {
        MODULE_ERRORS.with_label_values(&[module]);
    }
    for outcome in ["found", "unavailable"] {
        SESSIONS.with_label_values(&[outcome]);
    }
    lazy_static::initialize(&SESSION_STORE_PAUSED);
}
