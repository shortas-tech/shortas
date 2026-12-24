//! Conversion events: stored from their own stream, then matched to clicks.

pub mod attribution;
pub mod consumer;
pub mod reconciler;
pub mod record;
pub mod settings;
pub mod store;
#[cfg(test)]
mod store_tests;

use std::{future::Future, time::Duration};

use anyhow::Result;
use lazy_static::lazy_static;
use prometheus::{register_int_counter_vec, register_int_gauge, IntCounterVec, IntGauge};
pub use shortas_stream::{metrics_server, Tasks};
use shortas_stream::Counters;
use tokio_util::sync::CancellationToken;

use settings::Settings;
use store::ConversionStore;

lazy_static! {
    pub(crate) static ref RECORDS: IntCounterVec = register_int_counter_vec!(
        "conversion_records_total",
        "Conversion records by what became of them",
        &["outcome"]
    )
    .unwrap();
    pub(crate) static ref WAITING: IntGauge = register_int_gauge!(
        "conversion_events_waiting",
        "Conversion events waiting for their click"
    )
    .unwrap();
    pub(crate) static ref LATE: IntGauge = register_int_gauge!(
        "conversion_events_late",
        "Conversion events counted as unattributed whose click is still looked for"
    )
    .unwrap();
    pub(crate) static ref ERRORS: IntCounterVec = register_int_counter_vec!(
        "conversion_errors_total",
        "Failed conversion operations, which are retried",
        &["operation"]
    )
    .unwrap();
}


/// Adds the consumer, the reconciler and the late re-checks to `tasks`.
pub fn spawn(settings: &Settings, token: &CancellationToken, tasks: &mut Tasks) -> Result<()> {
    let store = ConversionStore::new(&settings.clickhouse);

    let stream = settings.conversion_stream()?;
    let counters = Counters::register("conversion", &stream)?;
    let config = consumer::reader_config(stream);
    let (mut storer, consumer_token) = (
        consumer::Storer { store: store.clone(), counters: counters.clone() },
        token.clone(),
    );
    tasks.spawn("consume", async move {
        shortas_stream::run(&config, &mut storer, &counters, &consumer_token).await;
    });

    let (interval, reconcile_store, reconcile_token) = (
        Duration::from_millis(settings.intervals.reconcile_millis),
        store.clone(),
        token.clone(),
    );
    tasks.spawn("reconcile", async move {
        repeat("reconcile", interval, &reconcile_token, || async {
            reconciler::reconcile(&reconcile_store, chrono::Utc::now()).await.map(drop)
        })
        .await;
    });

    let (interval, late_token) = (
        Duration::from_millis(settings.intervals.late_recheck_millis),
        token.clone(),
    );
    tasks.spawn("recheck_late", async move {
        repeat("recheck_late", interval, &late_token, || async {
            reconciler::recheck_late(&store, chrono::Utc::now()).await.map(drop)
        })
        .await;
    });
    Ok(())
}

/// Runs `operation` until cancelled, with a pause after each run. Errors are
/// counted and retried; panics end the task.
async fn repeat<F, T>(name: &str, pause: Duration, token: &CancellationToken, operation: F)
where
    F: Fn() -> T,
    T: Future<Output = Result<()>>,
{
    loop {
        tokio::select! {
            _ = token.cancelled() => return,
            result = operation() => {
                if let Err(e) = result {
                    ERRORS.with_label_values(&[name]).inc();
                    tracing::error!(error = %format!("{e:#}"), "Conversions: {name} failed");
                }
            }
        }
        tokio::select! {
            _ = token.cancelled() => return,
            _ = tokio::time::sleep(pause) => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn errors_are_retried_in_place() {
        let token = CancellationToken::new();
        let runs = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let (counted, stop) = (runs.clone(), token.clone());
        repeat("test", Duration::ZERO, &token, || {
            let (runs, stop) = (counted.clone(), stop.clone());
            async move {
                if runs.fetch_add(1, std::sync::atomic::Ordering::SeqCst) == 2 {
                    stop.cancel();
                }
                Err(anyhow::anyhow!("store unavailable"))
            }
        })
        .await;
        assert_eq!(runs.load(std::sync::atomic::Ordering::SeqCst), 3);
    }
}
