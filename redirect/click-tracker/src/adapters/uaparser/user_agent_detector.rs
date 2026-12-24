use std::sync::{Arc, OnceLock};

use moka::sync::Cache;
use tracing::info;
use uaparser::{Parser, UserAgentParser};

use crate::core::{Client, Device, OS, UserAgent, UserAgentDetector};

static USER_AGENT_PARSER: OnceLock<UserAgentParser> = OnceLock::new();

/// Browsers remembered. Parsing one takes hundreds of regular expressions,
/// and most clicks come from a few thousand different browsers.
const REMEMBERED: u64 = 20_000;
/// Longer ones are parsed each time, so that made-up ones can't fill the
/// memory.
const MAX_REMEMBERED_BYTES: usize = 1_024;

#[derive(Clone, Debug)]
pub struct UAParserUserAgentDetector {
    parser: &'static UserAgentParser,
    clients: Cache<String, Arc<Client>>,
}

impl UAParserUserAgentDetector {
    pub fn new(path: &str) -> Self {
        info!("  yaml -> {}", path);

        let parser = USER_AGENT_PARSER.get_or_init(|| {
            UserAgentParser::builder()
                .build_from_yaml(path)
                .expect("Parser creation failed")
        });

        UAParserUserAgentDetector { parser, clients: Cache::new(REMEMBERED) }
    }
}

impl UserAgentDetector for UAParserUserAgentDetector {
    fn parse_device(&self, user_agent: &str) -> Device {
        let uaparser_device = self.parser.parse_device(user_agent);

        Device {
            brand: uaparser_device.brand.map_or(None, |u| Some(u.to_string())),
            family: uaparser_device.family.to_string(),
            model: uaparser_device.model.map_or(None, |u| Some(u.to_string())),
        }
    }

    fn parse_os(&self, user_agent: &str) -> OS {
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

    fn parse_user_agent(&self, user_agent: &str) -> UserAgent {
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

    fn parse_client(&self, user_agent: &str) -> Client {
        if user_agent.len() > MAX_REMEMBERED_BYTES {
            return self.parse(user_agent);
        }
        if let Some(client) = self.clients.get(user_agent) {
            return Client::clone(&client);
        }
        let client = self.parse(user_agent);
        self.clients.insert(user_agent.to_owned(), Arc::new(client.clone()));
        client
    }
}

impl UAParserUserAgentDetector {
    fn parse(&self, user_agent: &str) -> Client {
        Client {
            user_agent: self.parse_user_agent(user_agent),
            os: self.parse_os(user_agent),
            device: self.parse_device(user_agent),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const IPHONE: &str = "Mozilla/5.0 (iPhone; CPU iPhone OS 17_2 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/17.2 Mobile/15E148 Safari/604.1";
    const BOT: &str = "Mozilla/5.0 (compatible; Googlebot/2.1; +http://www.google.com/bot.html)";

    #[test]
    fn a_remembered_browser_reads_as_before() {
        let detector = UAParserUserAgentDetector::new("../data/ua-parser/regexes.yaml");
        for user_agent in [IPHONE, BOT, ""] {
            let parsed = format!("{:?}", detector.parse(user_agent));
            for _ in 0..2 {
                assert_eq!(format!("{:?}", detector.parse_client(user_agent)), parsed);
            }
            assert!(detector.clients.contains_key(user_agent));
        }
        assert_eq!(detector.parse_client(IPHONE).device.family, "iPhone");
        assert_eq!(detector.parse_client(BOT).device.brand.as_deref(), Some("Spider"));
    }

    #[test]
    fn a_very_long_browser_name_is_not_remembered() {
        let detector = UAParserUserAgentDetector::new("../data/ua-parser/regexes.yaml");
        let long = format!("{IPHONE}{}", "x".repeat(MAX_REMEMBERED_BYTES));
        assert_eq!(detector.parse_client(&long).device.family, "iPhone");
        assert!(!detector.clients.contains_key(&long));
    }
}
