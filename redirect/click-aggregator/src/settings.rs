use anyhow::Context;
use config::{Config, ConfigError, Environment, File};
use serde_derive::Deserialize;
use shortas_stream::{EventStream, FluvioStream, KinesisStream, StreamConfig};

use crate::adapters::{clickhouse::settings::Clickhouse, fluvio::Fluvio};

#[derive(Debug, Deserialize, Clone)]
#[allow(unused)]
pub struct Server {
    pub threads: usize,
    pub listen_os_signals: bool,
    pub exit: bool,
}

#[derive(Debug, Deserialize, Clone)]
#[allow(unused)]
pub struct Settings {
    pub clickhouse: Clickhouse,
    /// Which stream clicks are read from.
    #[serde(default)]
    pub event_stream: EventStream,
    /// Needed for clicks over Fluvio.
    pub fluvio: Option<Fluvio>,
}
const DEV_RUN_MODE: &'static str = "development";
/// The name positions are committed under on Kinesis.
const KINESIS_CONSUMER: &str = "click_aggs";

/// Must be set on AWS.
const REQUIRED_ON_AWS: &[&str] = &[
    "event_stream.kinesis.click_stream",
    "event_stream.kinesis.positions_table",
    "clickhouse.click_stream_store.url",
    "clickhouse.click_stream_store.user",
    "clickhouse.click_stream_store.password",
];

impl Settings {
    /// The stream of enriched clicks.
    pub fn click_stream(&self) -> anyhow::Result<StreamConfig> {
        let kinesis = &self.event_stream.kinesis;
        if self.event_stream.is_kinesis() {
            return Ok(StreamConfig::Kinesis(KinesisStream {
                stream: kinesis.click_stream.clone(),
                consumer: KINESIS_CONSUMER.into(),
                positions_table: kinesis.positions_table.clone(),
            }));
        }
        let stream = &self.fluvio.as_ref().context("missing [fluvio] settings")?.click_stream;
        Ok(StreamConfig::Fluvio(FluvioStream {
            host: stream.host.clone(),
            topic: stream.topic.clone(),
            consumer: stream.consumer.clone(),
        }))
    }

    pub fn new(run_mode: Option<&str>, path: Option<&str>) -> Result<Self, ConfigError> {
        let run_mode = run_mode.unwrap_or(DEV_RUN_MODE);

        let path = path.expect("No configuration folder specified.");

        if shortas_common::aws::is_aws(run_mode) {
            return shortas_common::aws::load(path, run_mode, "APP", REQUIRED_ON_AWS)?.try_deserialize();
        }
        let s = Config::builder()
            // Start off by merging in the "default" configuration file
            .add_source(File::with_name(&format!("{}/default", path)))
            // Add in the current environment file
            // Default to 'development' env
            // Note that this file is _optional_
            .add_source(File::with_name(&format!("{}/{}", path, run_mode)).required(false))
            // Add in a local configuration file
            // This file shouldn't be checked in to git
            .add_source(File::with_name(&format!("{}/local", path)).required(false))
            // Add in settings from the environment (with a prefix of APP)
            // Eg.. `APP_DEBUG=1 ./target/app` would set the `debug` key
            .add_source(Environment::with_prefix("app").separator("__"))
            // You may also programmatically change settings
            //.set_override("database.url", "postgres://")?
            .build()?;

        // // Now that we're done, let's access our configuration
        // println!("debug: {:?}", s.get_bool("debug"));
        // println!("database: {:?}", s.get::<String>("database.url"));

        // // You can deserialize (and thus freeze) the entire configuration as

        s.try_deserialize()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CONFIG: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/config");

    #[test]
    fn fluvio_stays_the_stream_outside_aws() {
        for mode in ["development", "production", "test"] {
            let stream = Settings::new(Some(mode), Some(CONFIG)).unwrap().click_stream().unwrap();
            assert!(matches!(stream, StreamConfig::Fluvio(_)), "{mode}: {stream:?}");
        }
    }

    #[test]
    fn the_aws_profile_needs_only_its_required_settings() {
        let config = concat!(env!("CARGO_MANIFEST_DIR"), "/config");
        shortas_common::aws::testing::check_profile(config, "APP", REQUIRED_ON_AWS, |c| {
            c.try_deserialize::<Settings>()
        });
    }
}
