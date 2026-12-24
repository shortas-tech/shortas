use std::net::IpAddr;

pub use super::Location;

pub trait LocationDetector {
    fn detect(&self, ip_addr: &IpAddr) -> Option<Location>;
}
