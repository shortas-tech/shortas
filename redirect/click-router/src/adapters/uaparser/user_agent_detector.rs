use std::sync::Arc;

use moka::sync::Cache;
use tracing::info;
use uaparser::{Parser, UserAgentParser};

use crate::core::user_agent::{Device, UserAgent, UserAgentDetector, OS};

use super::settings::UAParser;

/// Browsers remembered. Parsing one takes hundreds of regular expressions,
/// and most visits come from a few thousand different browsers.
const REMEMBERED: u64 = 20_000;
/// Longer ones are parsed each time, so that made-up ones can't fill the
/// memory.
const MAX_REMEMBERED_BYTES: usize = 1_024;

#[derive(Clone, Debug)]
pub struct UAParserUserAgentDetector {
    parser: Arc<UserAgentParser>,
    // Apart, because most links need none of them and some only one.
    devices: Cache<String, Arc<Device>>,
    systems: Cache<String, Arc<OS>>,
    user_agents: Cache<String, Arc<UserAgent>>,
}

/// What `cache` remembers of `user_agent`, or else what `parse` finds.
fn remembered<T: Clone + Send + Sync + 'static>(
    cache: &Cache<String, Arc<T>>,
    user_agent: &str,
    parse: impl FnOnce() -> T,
) -> T {
    if user_agent.len() > MAX_REMEMBERED_BYTES {
        return parse();
    }
    if let Some(known) = cache.get(user_agent) {
        return T::clone(&known);
    }
    let parsed = parse();
    cache.insert(user_agent.to_owned(), Arc::new(parsed.clone()));
    parsed
}

impl UAParserUserAgentDetector {
    pub fn new(settings: &UAParser) -> Self {
        info!("  yaml -> {}", settings.yaml);

        let parser = UserAgentParser::builder()
            .build_from_yaml(&settings.yaml)
            .expect("Parser creation failed");

        UAParserUserAgentDetector {
            parser: Arc::new(parser),
            devices: Cache::new(REMEMBERED),
            systems: Cache::new(REMEMBERED),
            user_agents: Cache::new(REMEMBERED),
        }
    }
}

impl UserAgentDetector for UAParserUserAgentDetector {
    fn parse_device(&self, user_agent: &str) -> Device {
        remembered(&self.devices, user_agent, || self.read_device(user_agent))
    }

    fn parse_os(&self, user_agent: &str) -> OS {
        remembered(&self.systems, user_agent, || self.read_os(user_agent))
    }

    fn parse_user_agent(&self, user_agent: &str) -> UserAgent {
        remembered(&self.user_agents, user_agent, || self.read_user_agent(user_agent))
    }
}

impl UAParserUserAgentDetector {
    fn read_device(&self, user_agent: &str) -> Device {
        let uaparser_device = self.parser.parse_device(user_agent);

        Device {
            brand: uaparser_device.brand.map_or(None, |u| Some(u.to_string())),
            family: uaparser_device.family.to_string(),
            model: uaparser_device.model.map_or(None, |u| Some(u.to_string())),
        }
    }

    fn read_os(&self, user_agent: &str) -> OS {
        let uaparser_os = self.parser.parse_os(user_agent);

        OS {
            family: uaparser_os.family.to_string(),
            major: uaparser_os.major.map_or(None, |u| Some(u.to_string())),
            minor: uaparser_os.minor.map_or(None, |u| Some(u.to_string())),
            patch: uaparser_os.patch.map_or(None, |u| Some(u.to_string())),
            patch_minor: uaparser_os
                .patch_minor
                .map_or(None, |u| Some(u.to_string())),
        }
    }

    fn read_user_agent(&self, user_agent: &str) -> UserAgent {
        let uaparser_user_agent = self.parser.parse_user_agent(user_agent);
        UserAgent {
            family: uaparser_user_agent.family.to_string(),
            major: uaparser_user_agent
                .major
                .map_or(None, |u| Some(u.to_string())),
            minor: uaparser_user_agent
                .minor
                .map_or(None, |u| Some(u.to_string())),
            patch: uaparser_user_agent
                .patch
                .map_or(None, |u| Some(u.to_string())),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const IPHONE: &str = "Mozilla/5.0 (iPhone; CPU iPhone OS 17_2 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/17.2 Mobile/15E148 Safari/604.1";
    const BOT: &str = "Mozilla/5.0 (compatible; Googlebot/2.1; +http://www.google.com/bot.html)";

    fn detector() -> UAParserUserAgentDetector {
        UAParserUserAgentDetector::new(&UAParser { yaml: "../data/ua-parser/regexes.yaml".into() })
    }

    #[test]
    fn a_remembered_browser_reads_as_before() {
        let detector = detector();
        for user_agent in [IPHONE, BOT, ""] {
            for _ in 0..2 {
                assert_eq!(detector.parse_device(user_agent), detector.read_device(user_agent));
                assert_eq!(detector.parse_os(user_agent), detector.read_os(user_agent));
                assert_eq!(detector.parse_user_agent(user_agent), detector.read_user_agent(user_agent));
            }
            assert!(detector.devices.contains_key(user_agent));
        }
        assert_eq!(detector.parse_device(IPHONE).family, "iPhone");
        assert_eq!(detector.parse_device(BOT).brand.as_deref(), Some("Spider"));
    }

    #[test]
    fn a_very_long_browser_name_is_not_remembered() {
        let detector = detector();
        let long = format!("{IPHONE}{}", "x".repeat(MAX_REMEMBERED_BYTES));
        assert_eq!(detector.parse_device(&long).family, "iPhone");
        assert!(!detector.devices.contains_key(&long));
    }
}
