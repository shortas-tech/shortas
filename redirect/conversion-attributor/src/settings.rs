use anyhow::Context;
use config::{Config, ConfigError, Environment, File};
use serde_derive::Deserialize;
use shortas_stream::{EventStream, FluvioStream, KinesisStream, StreamConfig};

/// The conversion stream, as a Fluvio topic.
#[derive(Debug, Deserialize, Clone)]
pub struct Stream {
    pub host: String,
    pub topic: String,
    /// Offsets are committed under this name.
    pub consumer: String,
}

#[derive(Debug, Deserialize, Clone)]
pub struct Clickhouse {
    pub url: String,
    pub database: String,
    pub user: Option<String>,
    pub password: Option<String>,
    /// Where click aggregation stores clicks. Read only.
    #[serde(default = "default_clicks_table")]
    pub clicks_table: String,
}

fn default_clicks_table() -> String {
    "click_stream".into()
}

#[derive(Debug, Deserialize, Clone)]
pub struct Intervals {
    /// How often waiting events are matched again.
    pub reconcile_millis: u64,
    /// How often late events, whose click was not found in time, are
    /// matched again.
    pub late_recheck_millis: u64,
}

#[derive(Debug, Deserialize, Clone)]
pub struct Settings {
    /// Which stream conversions are read from.
    #[serde(default)]
    pub event_stream: EventStream,
    /// Needed for conversions over Fluvio.
    pub stream: Option<Stream>,
    pub clickhouse: Clickhouse,
    pub intervals: Intervals,
}

/// The name positions are committed under on Kinesis.
const KINESIS_CONSUMER: &str = "conversions";

/// Must be set on AWS.
const REQUIRED_ON_AWS: &[&str] = &[
    "event_stream.kinesis.conversion_stream",
    "event_stream.kinesis.positions_table",
    "clickhouse.url",
    "clickhouse.user",
    "clickhouse.password",
];

impl Settings {
    pub fn conversion_stream(&self) -> anyhow::Result<StreamConfig> {
        let kinesis = &self.event_stream.kinesis;
        if self.event_stream.is_kinesis() {
            return Ok(StreamConfig::Kinesis(KinesisStream {
                stream: kinesis.conversion_stream.clone(),
                consumer: KINESIS_CONSUMER.into(),
                positions_table: kinesis.positions_table.clone(),
            }));
        }
        let stream = self.stream.as_ref().context("missing [stream] settings")?;
        Ok(StreamConfig::Fluvio(FluvioStream {
            host: stream.host.clone(),
            topic: stream.topic.clone(),
            consumer: stream.consumer.clone(),
        }))
    }

    /// Reads `default`, then `{run_mode}` and `local` when present, then
    /// `APP__` environment variables, e.g. `APP__CLICKHOUSE__PASSWORD`.
    pub fn new(run_mode: &str, path: &str) -> Result<Self, ConfigError> {
        if shortas_common::aws::is_aws(run_mode) {
            return shortas_common::aws::load(path, run_mode, "APP", REQUIRED_ON_AWS)?.try_deserialize();
        }
        Config::builder()
            .add_source(File::with_name(&format!("{path}/default")))
            .add_source(File::with_name(&format!("{path}/{run_mode}")).required(false))
            .add_source(File::with_name(&format!("{path}/local")).required(false))
            .add_source(Environment::with_prefix("app").separator("__"))
            .build()?
            .try_deserialize()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CONFIG: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/config");

    #[test]
    fn reads_the_files_and_the_environment() {
        let settings = Settings::new("production", CONFIG).unwrap();
        let expected = StreamConfig::Fluvio(FluvioStream {
            host: "sc:9003".into(),
            topic: "conversion-stream-main".into(),
            consumer: "conversions".into(),
        });
        assert_eq!(settings.conversion_stream().unwrap(), expected);
        assert_eq!(settings.clickhouse.clicks_table, "click_stream");
        assert_eq!(settings.intervals.reconcile_millis, 5_000);

        std::env::set_var("APP__CLICKHOUSE__PASSWORD", "from-env");
        let settings = Settings::new("production", CONFIG);
        std::env::remove_var("APP__CLICKHOUSE__PASSWORD");
        assert_eq!(settings.unwrap().clickhouse.password.as_deref(), Some("from-env"));
    }

    #[test]
    fn fluvio_stays_the_stream_outside_aws() {
        for mode in ["development", "production", "test"] {
            let stream = Settings::new(mode, CONFIG).unwrap().conversion_stream().unwrap();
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
