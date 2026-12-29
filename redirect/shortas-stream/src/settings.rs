//! Which stream service an environment uses.

use serde::Deserialize;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Provider {
    #[default]
    Fluvio,
    Nats,
    Kinesis,
}

/// What a stream carries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Events {
    /// Raw clicks, from Click Router.
    Hits,
    /// Enriched clicks, from Click Tracker.
    Clicks,
    /// Conversions, from Click Router.
    Conversions,
}

/// The `[event_stream]` section, the same in every service. Fluvio topics keep
/// their own sections.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct EventStream {
    pub provider: Provider,
    pub nats: Nats,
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

/// The NATS servers, and what to create on them. Every service needs the same
/// values. Streams that exist are not changed.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(default)]
pub struct Nats {
    /// Addresses of the servers, separated by commas.
    pub url: String,
    pub user: Option<String>,
    pub password: Option<String>,
    pub hit_stream: String,
    pub click_stream: String,
    pub conversion_stream: String,
    /// The key-value bucket that readers keep their positions in.
    pub positions_bucket: String,
    /// Servers that keep a copy of each record.
    pub replicas: usize,
    /// Most a stream keeps. The oldest records are deleted first.
    pub max_gigabytes: u32,
    pub max_age_hours: u32,
}

impl Default for Nats {
    fn default() -> Self {
        Self {
            url: "nats://localhost:4222".into(),
            user: None,
            password: None,
            hit_stream: "hits".into(),
            click_stream: "clicks".into(),
            conversion_stream: "conversions".into(),
            positions_bucket: "stream-positions".into(),
            replicas: 1,
            max_gigabytes: 10,
            max_age_hours: 7 * 24,
        }
    }
}

impl EventStream {
    /// The stream of `events` to read, with positions committed as `consumer`.
    /// `None` on Fluvio, whose topics are set elsewhere.
    pub fn reading(&self, events: Events, consumer: &str) -> Option<StreamConfig> {
        let stream = self.name(events).to_string();
        let consumer = consumer.to_string();
        match self.provider {
            Provider::Fluvio => None,
            Provider::Nats => Some(StreamConfig::Nats(NatsStream { servers: self.nats.clone(), stream, consumer })),
            Provider::Kinesis => {
                let positions_table = self.kinesis.positions_table.clone();
                Some(StreamConfig::Kinesis(KinesisStream { stream, consumer, positions_table }))
            }
        }
    }

    /// Empty on Fluvio.
    pub(crate) fn name(&self, events: Events) -> &str {
        let (nats, kinesis) = (&self.nats, &self.kinesis);
        match (self.provider, events) {
            (Provider::Fluvio, _) => "",
            (Provider::Nats, Events::Hits) => &nats.hit_stream,
            (Provider::Nats, Events::Clicks) => &nats.click_stream,
            (Provider::Nats, Events::Conversions) => &nats.conversion_stream,
            (Provider::Kinesis, Events::Hits) => &kinesis.hit_stream,
            (Provider::Kinesis, Events::Clicks) => &kinesis.click_stream,
            (Provider::Kinesis, Events::Conversions) => &kinesis.conversion_stream,
        }
    }
}

/// A stream to read, and the name its positions are committed under.
#[derive(Debug, Clone, PartialEq)]
pub enum StreamConfig {
    Fluvio(FluvioStream),
    Nats(NatsStream),
    Kinesis(KinesisStream),
}

#[derive(Debug, Clone, PartialEq)]
pub struct FluvioStream {
    pub host: String,
    pub topic: String,
    pub consumer: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct NatsStream {
    pub servers: Nats,
    pub stream: String,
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
            Self::Nats(stream) => &stream.stream,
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
        assert_eq!(stream.provider, Provider::Kinesis);
        assert_eq!(stream.kinesis.hit_stream, "hits");
        assert_eq!(stream.kinesis.positions_table, "positions");
        assert_eq!(stream.kinesis.click_stream, "");
    }

    #[test]
    fn nats_needs_only_its_address() {
        let stream = load(
            "[event_stream]\nprovider = \"nats\"",
            &[("APP__EVENT_STREAM__NATS__URL", "nats://a:4222,nats://b:4222"), ("APP__EVENT_STREAM__NATS__REPLICAS", "3")],
        )
        .unwrap();
        let Some(StreamConfig::Nats(reading)) = stream.reading(Events::Clicks, "c") else { panic!("not on NATS") };
        assert_eq!((reading.stream.as_str(), reading.consumer.as_str()), ("clicks", "c"));
        assert_eq!(reading.servers.url, "nats://a:4222,nats://b:4222");
        assert_eq!(reading.servers.replicas, 3);
    }

    #[test]
    fn an_unknown_provider_is_refused() {
        assert!(load("[event_stream]\nprovider = \"kafka\"", &[]).is_err());
    }
}
