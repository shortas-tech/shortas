use std::{net::IpAddr, sync::Arc};

use anyhow::{Context, Result};
use maxminddb::{geoip2, MaxMindDbError, Reader};
use tracing::info;

use crate::core::location::{Country, LocationDetector};

use super::settings::GeoIP;

#[derive(Clone, Debug)]
pub struct GeoIPLocationDetector {
    reader: Arc<Reader<Vec<u8>>>,
}

impl GeoIPLocationDetector {
    pub fn new(settings: &GeoIP) -> Result<Self> {
        info!("  mmdb -> {}", settings.mmdb);

        let reader = Reader::open_readfile(&settings.mmdb)
            .with_context(|| format!("reading the geolocation database {}", settings.mmdb))?;

        Ok(Self {
            reader: Arc::new(reader),
        })
    }
}

impl LocationDetector for GeoIPLocationDetector {
    fn detect_country(&self, &ip_addr: &IpAddr) -> Option<Country> {
        let country_detect_result: Result<Option<geoip2::Country>, MaxMindDbError> =
            self.reader.lookup(ip_addr);

        if country_detect_result.is_err() {
            return None;
        }

        let country_lookup_result = country_detect_result.unwrap();

        match country_lookup_result {
            Some(country) => match country.country {
                Some(country) => Some(Country {
                    iso_code: country.iso_code.unwrap_or_default().to_ascii_lowercase(),
                }),
                None => None,
            },
            None => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_missing_database_is_an_error_naming_the_file() {
        let settings = GeoIP {
            mmdb: "/nowhere/country.mmdb".to_string(),
        };
        let error = GeoIPLocationDetector::new(&settings).unwrap_err();
        assert!(format!("{error:#}").contains("/nowhere/country.mmdb"), "{error:#}");
    }
}
