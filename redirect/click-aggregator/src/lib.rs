pub mod adapters;
pub mod core;
pub mod settings;
pub mod storer;

use std::time::Duration;

use shortas_stream::{Counters, ReaderConfig, Tasks};
use tokio_util::sync::CancellationToken;

use adapters::clickhouse::ClickhouseClickStreamStore;
pub use settings::Settings;

/// Most clicks in one INSERT, and so the most a crash can store twice. Each
/// INSERT also writes a part to every aggregate table, so fewer, larger
/// INSERTs mean far fewer parts for ClickHouse to merge. A burst of about
/// 9,000 clicks a second fills one batch every 2 seconds.
const MAX_BATCH: usize = 20_000;
/// Longest a click waits for others before its batch is stored. Clicks still
/// reach the stats within a few seconds.
const BATCH_TIME: Duration = Duration::from_secs(2);

/// Adds the reader, which stores clicks from the stream until `token` is
/// cancelled, reconnecting after stream errors.
pub fn spawn(settings: &Settings, token: &CancellationToken, tasks: &mut Tasks) {
    let stream = &settings.fluvio.click_stream;
    let config = ReaderConfig {
        host: stream.host.clone(),
        topic: stream.topic.clone(),
        consumer: stream.consumer.clone(),
        max_batch: MAX_BATCH,
        batch_time: BATCH_TIME,
    };
    let counters = Counters::register("aggregator").expect("aggregator counters are registered once");
    let mut storer = storer::Storer {
        store: ClickhouseClickStreamStore::new(&settings.clickhouse.click_stream_store),
        counters: counters.clone(),
        token: token.clone(),
    };
    let token = token.clone();
    tasks.spawn("read", async move {
        shortas_stream::run(&config, &mut storer, &counters, &token).await;
    });
}
