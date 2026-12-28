use std::{net::IpAddr, sync::Arc};

use anyhow::{Context, Result};
use maxminddb::{geoip2, Reader};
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
        // An unreadable record is an unknown place: it must not cost the visit.
        let record: geoip2::Country = self.reader.lookup(ip_addr).ok()?.decode().ok()??;
        if record.country.is_empty() {
            return None;
        }

        Some(Country {
            iso_code: record.country.iso_code.unwrap_or_default().to_ascii_lowercase(),
        })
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
