//! Which stream service an environment uses.

use serde::Deserialize;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Provider {
    #[default]
    Fluvio,
    Kinesis,
}

/// The `[event_stream]` section, the same in every service. Fluvio topics keep
/// their own sections.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct EventStream {
    pub provider: Provider,
    pub kinesis: Kinesis,
}

/// Names of the Kinesis streams and of the table that readers keep their
/// positions in. A service needs only the ones it uses.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Kinesis {
    /// Raw clicks, from Click Router.
    pub hit_stream: String,
    /// Enriched clicks, from Click Tracker.
    pub click_stream: String,
    /// Conversions, from Click Router.
    pub conversion_stream: String,
    pub positions_table: String,
}

impl EventStream {
    pub fn is_kinesis(&self) -> bool {
        self.provider == Provider::Kinesis
    }
}

/// A stream to read, and the name its positions are committed under.
#[derive(Debug, Clone, PartialEq)]
pub enum StreamConfig {
    Fluvio(FluvioStream),
    Kinesis(KinesisStream),
}

#[derive(Debug, Clone, PartialEq)]
pub struct FluvioStream {
    pub host: String,
    pub topic: String,
    pub consumer: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct KinesisStream {
    pub stream: String,
    pub consumer: String,
    pub positions_table: String,
}

impl StreamConfig {
    pub fn name(&self) -> &str {
        match self {
            Self::Fluvio(stream) => &stream.topic,
            Self::Kinesis(stream) => &stream.stream,
        }
    }
}

#[cfg(test)]
mod tests {
    use config::{Config, Environment, File, FileFormat};

    use super::*;

    #[derive(Deserialize)]
    struct Settings {
        #[serde(default)]
        event_stream: EventStream,
    }

    fn load(file: &str, env: &[(&str, &str)]) -> Result<EventStream, config::ConfigError> {
        let vars = env.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
        Config::builder()
            .add_source(File::from_str(file, FileFormat::Toml))
            .add_source(Environment::with_prefix("app").separator("__").source(Some(vars)))
            .build()?
            .try_deserialize::<Settings>()
            .map(|s| s.event_stream)
    }

    #[test]
    fn fluvio_unless_chosen_otherwise() {
        assert_eq!(load("", &[]).unwrap().provider, Provider::Fluvio);
    }

    #[test]
    fn names_come_from_the_environment() {
        let stream = load(
            "[event_stream]\nprovider = \"kinesis\"",
            &[
                ("APP__EVENT_STREAM__KINESIS__HIT_STREAM", "hits"),
                ("APP__EVENT_STREAM__KINESIS__POSITIONS_TABLE", "positions"),
            ],
        )
        .unwrap();
        assert!(stream.is_kinesis());
        assert_eq!(stream.kinesis.hit_stream, "hits");
        assert_eq!(stream.kinesis.positions_table, "positions");
        assert_eq!(stream.kinesis.click_stream, "");
    }

    #[test]
    fn an_unknown_provider_is_refused() {
        assert!(load("[event_stream]\nprovider = \"kafka\"", &[]).is_err());
    }
}
