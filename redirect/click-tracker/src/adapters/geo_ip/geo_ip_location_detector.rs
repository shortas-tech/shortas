use anyhow::{Context, Result};
use maxminddb::{Reader, geoip2};
use std::{net::IpAddr, sync::Arc};
use tracing::info;

use crate::core::{
    Country,
    location::{Location, LocationDetector},
};

use super::settings::GeoIP;

#[derive(Clone, Debug)]
pub struct GeoIPLocationDetector {
    reader: Arc<Reader<Vec<u8>>>,
}

impl GeoIPLocationDetector {
    pub fn new(settings: &GeoIP) -> Result<Self> {
        info!("  mmdb -> {}", &settings.mmdb);

        let reader = Reader::open_readfile(&settings.mmdb)
            .with_context(|| format!("reading the geolocation database {}", settings.mmdb))?;

        Ok(Self {
            reader: Arc::new(reader),
        })
    }
}

impl LocationDetector for GeoIPLocationDetector {
    fn detect(&self, ip_addr: &IpAddr) -> Option<Location> {
        // An unreadable record is an unknown place: it must not cost the click.
        let record: geoip2::City = self.reader.lookup(*ip_addr).ok()??;
        location_of(&record)
    }
}

/// The parts of a place `record` knows, or `None` when it knows neither.
/// A country-only database reads as records without a city.
fn location_of(record: &geoip2::City) -> Option<Location> {
    let country = record
        .country
        .as_ref()
        .and_then(|country| known(country.iso_code))
        .map(|code| Country {
            iso_code: code.to_ascii_lowercase(),
        });
    let city = record
        .city
        .as_ref()
        .and_then(|city| city.names.as_ref())
        .and_then(|names| known(names.get("en").copied()))
        .map(str::to_owned);

    (country.is_some() || city.is_some()).then_some(Location { country, city })
}

/// Names come from network operators, so they may be blank or padded.
fn known(value: Option<&str>) -> Option<&str> {
    value.map(str::trim).filter(|value| !value.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record<'a>(country: Option<&'a str>, city: Option<&'a str>) -> geoip2::City<'a> {
        geoip2::City {
            country: country.map(|code| geoip2::country::Country {
                iso_code: Some(code),
                geoname_id: None,
                is_in_european_union: None,
                names: None,
            }),
            city: city.map(|name| geoip2::city::City {
                names: Some([("en", name)].into()),
                geoname_id: None,
            }),
            continent: None,
            location: None,
            postal: None,
            registered_country: None,
            represented_country: None,
            subdivisions: None,
            traits: None,
        }
    }

    fn place(country: Option<&str>, city: Option<&str>) -> Option<Location> {
        Some(Location {
            country: country.map(|code| Country {
                iso_code: code.to_string(),
            }),
            city: city.map(str::to_string),
        })
    }

    #[test]
    fn country_and_city_are_read() {
        assert_eq!(
            location_of(&record(Some("DE"), Some("Berlin"))),
            place(Some("de"), Some("Berlin"))
        );
    }

    #[test]
    fn known_parts_are_kept_without_the_others() {
        assert_eq!(location_of(&record(Some("GB"), None)), place(Some("gb"), None));
        assert_eq!(location_of(&record(None, Some("Berlin"))), place(None, Some("Berlin")));
    }

    #[test]
    fn blank_values_are_unknown() {
        assert_eq!(location_of(&record(Some("DE"), Some("  "))), place(Some("de"), None));
        assert_eq!(location_of(&record(Some(""), Some(" Berlin "))), place(None, Some("Berlin")));
        assert_eq!(location_of(&record(Some(""), Some(""))), None);
    }

    #[test]
    fn an_empty_record_is_no_place() {
        assert_eq!(location_of(&record(None, None)), None);
    }

    #[test]
    fn a_missing_database_is_an_error_naming_the_file() {
        let settings = GeoIP {
            mmdb: "/nowhere/city.mmdb".to_string(),
        };
        let error = GeoIPLocationDetector::new(&settings).unwrap_err();
        assert!(format!("{error:#}").contains("/nowhere/city.mmdb"), "{error:#}");
    }
}
