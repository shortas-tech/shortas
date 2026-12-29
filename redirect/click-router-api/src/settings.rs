use config::{Config, ConfigError, Environment, File};
use serde_derive::Deserialize;
use shortas_common::shutdown::ShutdownSettings;

use crate::adapters::{
    aws::aws_settings::AWS,
    mongodb::settings::Mongodb,
    rabbitmq::settings::RabbitMqSettings,
};

#[derive(Debug, Deserialize, Clone)]
#[allow(unused)]
pub struct Server {
    pub threads: usize,
    pub listen_os_signals: bool,
    pub exit: bool,
    pub port: Option<u16>,
}

#[derive(Debug, Deserialize, Clone)]
#[allow(unused)]
pub struct Settings {
    pub aws: AWS,
    /// Needed in every run mode but the AWS ones.
    pub mongodb: Option<Mongodb>,
    pub server: Server,
    pub rabbitmq: Option<RabbitMqSettings>,
    #[serde(default)]
    pub shutdown: ShutdownSettings,
}
const DEV_RUN_MODE: &str = "development";

/// Must be set on AWS.
const REQUIRED_ON_AWS: &[&str] = &[
    "aws.dynamo.encryption_table",
    "aws.dynamo.routes_table",
    "aws.dynamo.user_settings_table",
    "aws.dynamo.conversions_table",
    "rabbitmq.uri",
];

impl Settings {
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

    #[test]
    fn the_aws_profile_needs_only_its_required_settings() {
        let config = concat!(env!("CARGO_MANIFEST_DIR"), "/config");
        shortas_common::aws::testing::check_profile(config, "APP", REQUIRED_ON_AWS, |c| {
            c.try_deserialize::<Settings>()
        });
    }
}
