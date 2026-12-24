//! Tracker metrics. The reader's own counters are `tracker_stream_*` and
//! `tracker_unreadable_total`.

use lazy_static::lazy_static;
use prometheus::{IntCounter, IntCounterVec, register_int_counter, register_int_counter_vec};

lazy_static! {
    /// Hits read, by outcome: `published` (a click, sent on), `ignored`
    /// (not a click) or `unreadable`. Also `too_large`, for a published click
    /// that Kinesis can't take.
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
    /// Enrichment that failed; the click is still published without it.
    pub static ref MODULE_ERRORS: IntCounterVec = register_int_counter_vec!(
        "tracker_module_errors_total",
        "Enrichment steps that failed, by module",
        &["module"]
    )
    .unwrap();
}

/// Registers the metrics, so they read 0 before anything happens.
pub fn init() {
    for outcome in ["published", "ignored", "unreadable", "too_large"] {
        CLICKS.with_label_values(&[outcome]);
    }
    lazy_static::initialize(&PUBLISH_RETRIES);
    lazy_static::initialize(&MODULE_ERRORS);
}
