use std::{net::IpAddr, str::FromStr};

use crate::adapters::RequestType;

use super::{client_address::TrustedProxies, flow_router::Request};

#[derive(Clone, Debug)]
pub struct IPInfo {
    pub address: IpAddr,
}

const DEBUG_IP_PARAM: &'static str = "x_debug_ip";

/// The address a click came from, believing only trusted proxies.
#[derive(Clone, Default)]
pub struct IPExtractor {
    proxies: TrustedProxies,
}

impl IPExtractor {
    /// Believes no forwarded address.
    pub fn new() -> Self {
        Self::default()
    }

    pub fn trusting(proxies: TrustedProxies) -> Self {
        Self { proxies }
    }
}

fn get_debug(request: &RequestType) -> Option<String> {
    let queries = request.queries();

    let param_value = queries.get(DEBUG_IP_PARAM);

    if param_value.is_some() {
        return param_value.cloned();
    }

    let header_value = request.headers().get(DEBUG_IP_PARAM).cloned();

    if let Some(header) = header_value {
        return Some(header.to_str().unwrap_or_default().to_string());
    }

    None
}

impl IPExtractor {
    /// With `debug`, a debug address wins; only routes that allow debugging
    /// ask for it. Otherwise the connection's address, or the one a trusted
    /// proxy forwarded.
    pub fn detect(&self, request: &RequestType, debug: bool) -> Option<IPInfo> {
        if debug {
            if let Some(debug_ip) = get_debug(&request) {
                tracing::warn!("Debug IP address detected.");
                let addr = IpAddr::from_str(debug_ip.as_str());

                if let Ok(addr) = addr {
                    return Some(IPInfo { address: addr });
                }
            }
        }

        let peer = request.remote_addr()?;
        Some(IPInfo {
            address: self.proxies.client_address(peer.ip(), request.headers()),
        })
    }
}


#[cfg(test)]
mod tests {
    use std::net::SocketAddr;

    use crate::core::flow_router::RequestData;

    use super::*;

    fn request<'a>(peer: &str, headers: &[(&'static str, &str)]) -> RequestType<'a> {
        let mut data = RequestData {
            remote_addr: Some(SocketAddr::new(peer.parse().unwrap(), 443)),
            ..Default::default()
        };
        for (name, value) in headers {
            data.headers.append(*name, value.parse().unwrap());
        }
        RequestType::Test(data)
    }

    fn detect(trusted: &[&str], request: &RequestType, debug: bool) -> Option<IpAddr> {
        let trusted: Vec<String> = trusted.iter().map(|t| t.to_string()).collect();
        IPExtractor::trusting(TrustedProxies::parse(&trusted).unwrap())
            .detect(request, debug)
            .map(|info| info.address)
    }

    fn ip(address: &str) -> Option<IpAddr> {
        Some(address.parse().unwrap())
    }

    #[test]
    fn a_direct_client_cannot_forge_its_address() {
        let req = request("203.0.113.7", &[("x-forwarded-for", "8.8.4.4")]);
        assert_eq!(detect(&["10.1.0.0/16"], &req, false), ip("203.0.113.7"));
    }

    #[test]
    fn a_trusted_load_balancer_forwards_the_client() {
        let req = request("10.1.0.5", &[("x-forwarded-for", "8.8.4.4, 198.51.100.20")]);
        assert_eq!(detect(&["10.1.0.0/16"], &req, false), ip("198.51.100.20"));
    }

    #[test]
    fn a_chain_of_trusted_proxies_is_followed() {
        let req = request("10.1.4.5", &[("x-forwarded-for", "198.51.100.20, 10.1.2.3")]);
        assert_eq!(detect(&["10.1.0.0/16"], &req, false), ip("198.51.100.20"));
    }

    #[test]
    fn without_trusted_proxies_the_connection_counts() {
        let req = request("10.1.0.5", &[("x-forwarded-for", "198.51.100.20")]);
        assert_eq!(detect(&[], &req, false), ip("10.1.0.5"));
    }

    #[test]
    fn ipv4_mapped_proxies_are_recognised() {
        let req = request("::ffff:10.1.0.5", &[("x-forwarded-for", "198.51.100.20")]);
        assert_eq!(detect(&["10.1.0.0/16"], &req, false), ip("198.51.100.20"));
    }

    #[test]
    fn debug_addresses_count_only_when_asked() {
        let req = request("203.0.113.7", &[(DEBUG_IP_PARAM, "183.143.0.3")]);
        assert_eq!(detect(&[], &req, true), ip("183.143.0.3"));
        assert_eq!(detect(&[], &req, false), ip("203.0.113.7"));
    }

    #[test]
    fn no_connection_address_means_none() {
        let mut data = RequestData::default();
        data.headers.insert("x-forwarded-for", "8.8.4.4".parse().unwrap());
        assert_eq!(detect(&["0.0.0.0/0"], &RequestType::Test(data), false), None);
    }
}
