//! Settings on AWS, for every service.
//!
//! Elsewhere, services merge `default.toml` with the run mode's file. On AWS
//! they read only `aws.toml`, which is the same in every environment, and
//! environment variables, so a value meant for local development is never
//! used. What differs between environments must be set, or the service stops.

use std::collections::HashMap;

use config::{Config, ConfigError, Environment, File};

/// Whether `run_mode` is one on AWS, where stores are managed services.
pub fn is_aws(run_mode: &str) -> bool {
    run_mode.starts_with("aws")
}

/// Loads `{path}/{run_mode}.toml` and variables such as
/// `{prefix}__SECTION__KEY`. An error names the variable of every setting in
/// `required`, such as `section.key`, that is missing or empty.
pub fn load(path: &str, run_mode: &str, prefix: &str, required: &[&str]) -> Result<Config, ConfigError> {
    load_from(path, run_mode, prefix, required, std::env::vars().collect())
}

fn load_from(
    path: &str,
    run_mode: &str,
    prefix: &str,
    required: &[&str],
    variables: HashMap<String, String>,
) -> Result<Config, ConfigError> {
    let config = Config::builder()
        .add_source(File::with_name(&format!("{path}/{run_mode}")))
        .add_source(Environment::with_prefix(prefix).separator("__").source(Some(variables)))
        .build()?;
    let missing: Vec<String> = required
        .iter()
        .filter(|key| config.get_string(key).map_or(true, |value| value.trim().is_empty()))
        .map(|key| variable(prefix, key))
        .collect();
    if missing.is_empty() {
        return Ok(config);
    }
    Err(ConfigError::Message(format!("missing settings: set {}", missing.join(", "))))
}

fn variable(prefix: &str, key: &str) -> String {
    format!("{prefix}__{}", key.replace('.', "__").to_uppercase())
}

/// Checks for the tests of every service.
#[cfg(feature = "testing")]
pub mod testing {
    use super::*;

    /// Fails unless `{path}/aws.toml` names no environment, `read` accepts it
    /// with only `required` set, and leaving out any of those is an error
    /// naming its variable.
    pub fn check_profile<T>(
        path: &str,
        prefix: &str,
        required: &[&str],
        read: impl Fn(Config) -> Result<T, ConfigError>,
    ) -> T {
        let text = std::fs::read_to_string(format!("{path}/aws.toml")).expect("aws.toml");
        for line in text.lines().filter(|line| !line.trim_start().starts_with('#')) {
            for word in line.to_lowercase().split(|c: char| !c.is_alphanumeric()) {
                let named = ["dev", "prod", "production", "staging", "main", "local", "localhost", "guest"];
                assert!(!named.contains(&word), "aws.toml is not the same in every environment: {line}");
            }
        }

        let all: HashMap<String, String> =
            required.iter().map(|key| (variable(prefix, key), "value".to_string())).collect();
        for key in required {
            let name = variable(prefix, key);
            let mut without = all.clone();
            without.remove(&name);
            let empty = [(name.clone(), " ".to_string())].into_iter().collect();
            for variables in [without.clone(), without.into_iter().chain::<HashMap<_, _>>(empty).collect()] {
                let error = load_from(path, "aws", prefix, required, variables)
                    .err()
                    .unwrap_or_else(|| panic!("{name} is not missed"))
                    .to_string();
                assert!(error.ends_with(&format!("set {name}")), "{error}");
            }
        }
        load_from(path, "aws", prefix, required, all)
            .and_then(read)
            .unwrap_or_else(|error| panic!("aws.toml does not load with the required settings alone: {error}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn variables_are_named_as_they_are_set() {
        assert_eq!(variable("APP", "aws.dynamo.routes_table"), "APP__AWS__DYNAMO__ROUTES_TABLE");
    }

    #[test]
    fn a_run_mode_without_a_file_is_an_error() {
        assert!(load_from("/nonexistent", "aws", "APP", &[], HashMap::new()).is_err());
    }

    #[test]
    fn only_aws_run_modes_are_on_aws() {
        assert!(is_aws("aws"));
        assert!(!is_aws("production"));
        assert!(!is_aws("development"));
    }
}
