use config::{Config, ConfigError, Environment, File};
use serde_derive::Deserialize;
use shortas_common::shutdown::ShutdownSettings;
use shortas_stream::EventStream;

use crate::adapters::aws::settings::AWS;
use crate::adapters::fluvio::settings::{Fluvio, HitStreamConfig};
use crate::adapters::geo_ip::settings::GeoIP;
use crate::adapters::moka::settings::Moka;
use crate::adapters::mongodb::settings::Mongodb;
use crate::adapters::rabbitmq::settings::RabbitMqSettings;
use crate::adapters::uaparser::settings::UAParser;
use crate::core::rate_limit::Rate;

#[derive(Default, Debug, Deserialize, Clone)]
#[allow(unused)]
pub struct Redirect {
    pub not_found_url: String,
    pub index_url: String,
    pub blocked_url: String,
    /// Base URL for fetching stored QR images (e.g., "http://minio-nginx/route-images")
    /// QR images are fetched from: {qr_images_base_url}/{owner_id}/{route_id}/qr.svg
    #[serde(default)]
    pub qr_images_base_url: Option<String>,
    /// Add `shortas_cid` to the destinations of routes covered by conversions.
    #[serde(default)]
    pub click_ids_enabled: bool,
}
#[derive(Default, Debug, Deserialize, Clone)]
#[allow(unused)]
pub struct Server {
    pub threads: usize,
    pub listen_os_signals: bool,
    pub exit: bool,
}
/// Conversion endpoints.
#[derive(Debug, Deserialize, Clone)]
#[serde(default)]
pub struct Conversions {
    pub enabled: bool,
    /// The Fluvio topic. Must be acknowledged, so the linger time delays every response.
    pub stream: HitStreamConfig,
    pub max_concurrent_requests: usize,
    /// Per client address. Servers with a valid secret key are exempt.
    pub address_rate: Rate,
    /// Per conversion, separately for browsers and servers.
    pub key_rate: Rate,
}

impl Default for Conversions {
    fn default() -> Self {
        Self {
            enabled: false,
            stream: HitStreamConfig {
                host: "sc:9003".into(),
                topic: "conversion-stream-main".into(),
                batch_size: 100_000,
                linger: 5,
            },
            max_concurrent_requests: 256,
            address_rate: Rate { per_second: 20.0, burst: 100.0 },
            key_rate: Rate { per_second: 200.0, burst: 1_000.0 },
        }
    }
}

/// Where requests come from.
#[derive(Debug, Default, Deserialize, Clone)]
#[serde(default)]
pub struct Network {
    /// Networks or addresses whose `X-Forwarded-For` is believed, for clicks
    /// and conversions alike. In an environment variable, separate them with
    /// commas.
    #[serde(deserialize_with = "list_or_commas")]
    pub trusted_proxies: Vec<String>,
    /// Trusted proxies start every connection to the HTTP and HTTPS ports with
    /// a PROXY protocol header, which names the visitor.
    pub proxy_protocol: bool,
}

/// A list, or one string of comma-separated items as environment variables
/// give it.
fn list_or_commas<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Vec<String>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Items {
        List(Vec<String>),
        Commas(String),
    }
    Ok(match <Items as serde::Deserialize>::deserialize(d)? {
        Items::List(items) => items,
        Items::Commas(text) => text
            .split(',')
            .map(str::trim)
            .filter(|item| !item.is_empty())
            .map(String::from)
            .collect(),
    })
}

/// HTTPS listener settings.
#[derive(Debug, Deserialize, Clone)]
#[serde(default)]
pub struct Tls {
    /// Pick the certificate by requested server name. When off, every
    /// connection gets the fallback certificate.
    pub sni_enabled: bool,
    /// PEM files of the fallback certificate. A self-signed one is generated
    /// at startup when neither is set.
    pub fallback_cert_path: Option<String>,
    pub fallback_key_path: Option<String>,
    /// How long a handshake waits for a certificate before using the fallback.
    pub lookup_timeout_millis: u64,
    /// How long a client gets to finish the handshake.
    pub handshake_timeout_seconds: u64,
}

impl Default for Tls {
    fn default() -> Self {
        Self {
            sni_enabled: false,
            fallback_cert_path: None,
            fallback_key_path: None,
            lookup_timeout_millis: 2_000,
            handshake_timeout_seconds: 10,
        }
    }
}

#[derive(Default, Debug, Deserialize, Clone)]
#[allow(unused)]
pub struct Settings {
    #[serde(default)]
    pub tls: Tls,
    #[serde(default)]
    pub network: Network,
    #[serde(default)]
    pub conversions: Conversions,
    pub aws: AWS,
    /// Needed in every run mode but the AWS ones.
    pub mongodb: Option<Mongodb>,
    /// Which stream clicks and conversions go to.
    #[serde(default)]
    pub event_stream: EventStream,
    /// Needed for clicks over Fluvio.
    pub fluvio: Option<Fluvio>,
    pub moka: Moka,
    pub uaparser: UAParser,
    pub geo_ip: GeoIP,
    pub server: Server,
    pub redirect: Redirect,
    pub rabbitmq: Option<RabbitMqSettings>,
    #[serde(default)]
    pub shutdown: ShutdownSettings,
}
const DEV_RUN_MODE: &'static str = "development";

/// Must be set on AWS.
const REQUIRED_ON_AWS: &[&str] = &[
    "aws.dynamo.encryption_table",
    "aws.dynamo.routes_table",
    "aws.dynamo.user_settings_table",
    "aws.dynamo.conversions_table",
    "event_stream.kinesis.hit_stream",
    "event_stream.kinesis.conversion_stream",
    "rabbitmq.uri",
    "redirect.not_found_url",
    "redirect.index_url",
    "redirect.blocked_url",
    "redirect.qr_images_base_url",
];

impl Settings {
    pub fn new(run_mode: Option<&str>, path: Option<&str>) -> Result<Self, ConfigError> {
        // Settings from the environment, with a prefix of APP,
        // eg. `APP__REDIRECT__CLICK_IDS_ENABLED=true`.
        Self::with_environment(run_mode, path, Environment::with_prefix("app").separator("__"))
    }

    fn with_environment(
        run_mode: Option<&str>,
        path: Option<&str>,
        environment: Environment,
    ) -> Result<Self, ConfigError> {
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
            .add_source(environment)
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
    use shortas_stream::Provider;

    use super::*;

    fn load(run_mode: &str, env: &[(&str, &str)]) -> Settings {
        let vars = env.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
        let environment = Environment::with_prefix("app").separator("__").source(Some(vars));
        Settings::with_environment(Some(run_mode), Some("config"), environment).unwrap()
    }

    #[test]
    fn trusted_proxies_default_to_none() {
        assert!(load("development", &[]).network.trusted_proxies.is_empty());
    }

    #[test]
    fn trusted_proxies_come_from_the_environment_separated_by_commas() {
        let settings = load("development", &[("APP__NETWORK__TRUSTED_PROXIES", "10.1.0.0/16, 192.0.2.7")]);
        assert_eq!(settings.network.trusted_proxies, ["10.1.0.0/16", "192.0.2.7"]);
    }

    #[test]
    fn no_run_mode_trusts_a_proxy() {
        for mode in ["development", "production", "test"] {
            let network = load(mode, &[]).network;
            assert!(network.trusted_proxies.is_empty() && !network.proxy_protocol, "{mode}");
        }
        assert!(load("production", &[("APP__NETWORK__PROXY_PROTOCOL", "true")]).network.proxy_protocol);
    }

    #[test]
    fn fluvio_stays_the_stream_outside_aws() {
        for mode in ["development", "production", "test"] {
            let settings = load(mode, &[]);
            assert!(settings.event_stream.provider == Provider::Fluvio, "{mode}");
            assert!(settings.fluvio.is_some(), "{mode}");
        }
    }

    #[test]
    fn the_aws_profile_needs_only_its_required_settings() {
        let config = concat!(env!("CARGO_MANIFEST_DIR"), "/config");
        shortas_common::aws::testing::check_profile(config, "APP", REQUIRED_ON_AWS, |c| {
            let settings = c.try_deserialize::<Settings>()?;
            // Visitors connect directly, so nothing they claim is believed.
            assert!(settings.network.trusted_proxies.is_empty());
            assert!(!settings.network.proxy_protocol);
            Ok(settings)
        });
    }
}
