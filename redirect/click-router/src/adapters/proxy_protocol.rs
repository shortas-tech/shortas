//! The PROXY protocol, with which a TCP load balancer names the visitor
//! before the visitor's own bytes.

use std::{
    future::Future,
    io,
    net::SocketAddr,
    pin::Pin,
    sync::Arc,
    task::{Context, Poll},
    time::Duration,
};

use anyhow::{ensure, Result};
use axum::extract::ConnectInfo;
use axum_server::accept::Accept;
use http::Request;
use lazy_static::lazy_static;
use ppp::{v1, v2};
use prometheus::{register_int_counter_vec, IntCounterVec};
use tokio::{
    io::AsyncReadExt,
    net::TcpStream,
    time::{timeout_at, Instant},
};
use tower::Service;

use crate::{
    core::client_address::TrustedProxies,
    settings::{Network, Tls},
};

/// The header named a visitor.
const FORWARDED: &str = "forwarded";
/// The header marked the connection as the proxy's own, or named nobody.
const OWN: &str = "own";
/// Not from a trusted proxy, so no header was expected.
const DIRECT: &str = "direct";
const MISSING: &str = "missing";
const INVALID: &str = "invalid";
const TIMEOUT: &str = "timeout";
/// Closed before the header was complete, as by a check that only connects.
const CLOSED: &str = "closed";

const RESULTS: [&str; 7] = [FORWARDED, OWN, DIRECT, MISSING, INVALID, TIMEOUT, CLOSED];

lazy_static! {
    static ref HEADERS: IntCounterVec = {
        let counter = register_int_counter_vec!(
            "click_router_proxy_headers_total",
            "Connections by the result of reading their PROXY header",
            &["result"]
        )
        .expect("PROXY metrics are registered once");
        for result in RESULTS {
            counter.with_label_values(&[result]);
        }
        counter
    };
}

const V1_START: &[u8] = b"PROXY ";
const V1_MAX_LENGTH: usize = 107;
/// The signature, version, kind and length of a version 2 header.
const V2_FIXED_LENGTH: usize = 16;
/// Addresses take at most 216 bytes. The rest is for extra fields, which are
/// ignored.
const V2_MAX_LENGTH: usize = 1024;
/// Enough to tell the versions apart, and less than any complete header.
const START_LENGTH: usize = v2::PROTOCOL_PREFIX.len();

/// Reads the header, and nothing after it. `None` if it names no address.
async fn read_header(stream: &mut TcpStream) -> Result<Option<SocketAddr>, &'static str> {
    let mut buffer = [0; V2_MAX_LENGTH];
    let mut length = 0;
    while length < START_LENGTH {
        length += read_some(stream, &mut buffer[length..START_LENGTH]).await?;
        let start = &buffer[..length];
        let version_1 = start.starts_with(&V1_START[..length.min(V1_START.len())]);
        if !version_1 && !v2::PROTOCOL_PREFIX.starts_with(start) {
            return Err(MISSING);
        }
    }

    if buffer.starts_with(V1_START) {
        // Only up to the end of the line, because what follows isn't ours.
        while buffer[length - 1] != b'\n' {
            let rest = &mut buffer[length..V1_MAX_LENGTH];
            if rest.is_empty() {
                return Err(INVALID);
            }
            let waiting = stream.peek(rest).await.map_err(|_| CLOSED)?;
            let line_end = rest[..waiting].iter().position(|byte| *byte == b'\n');
            let wanted = line_end.map_or(waiting, |end| end + 1);
            length += read_some(stream, &mut rest[..wanted]).await?;
        }
        let header = v1::Header::try_from(&buffer[..length]).map_err(|_| INVALID)?;
        return Ok(match header.addresses {
            v1::Addresses::Tcp4(a) => Some((a.source_address, a.source_port).into()),
            v1::Addresses::Tcp6(a) => Some((a.source_address, a.source_port).into()),
            v1::Addresses::Unknown => None,
        });
    }

    stream.read_exact(&mut buffer[length..V2_FIXED_LENGTH]).await.map_err(|_| CLOSED)?;
    let rest = u16::from_be_bytes([buffer[V2_FIXED_LENGTH - 2], buffer[V2_FIXED_LENGTH - 1]]);
    let end = V2_FIXED_LENGTH + usize::from(rest);
    let rest = buffer.get_mut(V2_FIXED_LENGTH..end).ok_or(INVALID)?;
    stream.read_exact(rest).await.map_err(|_| CLOSED)?;
    let header = v2::Header::try_from(&buffer[..end]).map_err(|_| INVALID)?;
    Ok(match (header.command, header.addresses) {
        (v2::Command::Proxy, v2::Addresses::IPv4(a)) => Some((a.source_address, a.source_port).into()),
        (v2::Command::Proxy, v2::Addresses::IPv6(a)) => Some((a.source_address, a.source_port).into()),
        _ => None,
    })
}

async fn read_some(stream: &mut TcpStream, buffer: &mut [u8]) -> Result<usize, &'static str> {
    match stream.read(buffer).await {
        Ok(0) | Err(_) => Err(CLOSED),
        Ok(length) => Ok(length),
    }
}

/// Who has to send a header, and how soon.
#[derive(Debug, Clone)]
pub struct ProxyProtocol {
    trusted: Arc<TrustedProxies>,
    limit: Duration,
}

impl ProxyProtocol {
    /// `None` when it is turned off.
    pub fn new(network: &Network, tls: &Tls) -> Result<Option<Self>> {
        if !network.proxy_protocol {
            return Ok(None);
        }
        ensure!(
            !network.trusted_proxies.is_empty(),
            "network.proxy_protocol is on, but network.trusted_proxies is empty"
        );
        lazy_static::initialize(&HEADERS);
        Ok(Some(Self {
            trusted: Arc::new(TrustedProxies::parse(&network.trusted_proxies)?),
            limit: Duration::from_secs(tls.handshake_timeout_seconds),
        }))
    }

    /// The address from the header, if there is one to believe.
    async fn forwarded(&self, stream: &mut TcpStream, deadline: Instant) -> io::Result<Option<SocketAddr>> {
        // Fails when the connection was closed at once, as checks do.
        let peer = stream.peer_addr().inspect_err(|_| HEADERS.with_label_values(&[CLOSED]).inc())?;
        if !self.trusted.contains(peer.ip()) {
            HEADERS.with_label_values(&[DIRECT]).inc();
            return Ok(None);
        }
        let header = timeout_at(deadline, read_header(stream)).await.unwrap_or(Err(TIMEOUT));
        let result = match header {
            Ok(Some(_)) => FORWARDED,
            Ok(None) => OWN,
            Err(result) => result,
        };
        HEADERS.with_label_values(&[result]).inc();
        header.map_err(|result| io::Error::other(format!("PROXY header: {result}")))
    }
}

/// Reads the PROXY header, if one is expected, before `inner` gets the
/// connection. Both together have the time limit of a handshake.
#[derive(Clone)]
pub struct ProxyAcceptor<A> {
    inner: A,
    protocol: Option<ProxyProtocol>,
}

impl<A> ProxyAcceptor<A> {
    pub fn new(inner: A, protocol: Option<ProxyProtocol>) -> Self {
        Self { inner, protocol }
    }
}

impl<A, S> Accept<TcpStream, S> for ProxyAcceptor<A>
where
    A: Accept<TcpStream, S> + Clone + Send + Sync + 'static,
    A::Future: Send,
    A::Stream: Send,
    A::Service: Send,
    S: Send + 'static,
{
    type Stream = A::Stream;
    type Service = Forwarded<A::Service>;
    type Future = Pin<Box<dyn Future<Output = io::Result<(Self::Stream, Self::Service)>> + Send>>;

    fn accept(&self, mut stream: TcpStream, service: S) -> Self::Future {
        let Self { inner, protocol } = self.clone();

        Box::pin(async move {
            let Some(protocol) = protocol else {
                let (stream, inner) = inner.accept(stream, service).await?;
                return Ok((stream, Forwarded { inner, address: None }));
            };
            let deadline = Instant::now() + protocol.limit;
            let address = protocol.forwarded(&mut stream, deadline).await?;
            let (stream, inner) = timeout_at(deadline, inner.accept(stream, service))
                .await
                .map_err(|_| io::Error::from(io::ErrorKind::TimedOut))??;
            Ok((stream, Forwarded { inner, address }))
        })
    }
}

#[derive(Clone, Copy)]
struct ForwardedAddress(SocketAddr);

/// Adds the forwarded address to every request of a connection.
#[derive(Clone)]
pub struct Forwarded<S> {
    inner: S,
    address: Option<SocketAddr>,
}

impl<S: Service<Request<B>>, B> Service<Request<B>> for Forwarded<S> {
    type Response = S::Response;
    type Error = S::Error;
    type Future = S::Future;

    fn poll_ready(&mut self, cx: &mut Context<'_>) -> Poll<Result<(), S::Error>> {
        self.inner.poll_ready(cx)
    }

    fn call(&mut self, mut request: Request<B>) -> S::Future {
        if let Some(address) = self.address {
            request.extensions_mut().insert(ForwardedAddress(address));
        }
        self.inner.call(request)
    }
}

/// Makes the forwarded address the connection's, for the handlers. Only here,
/// because the server sets `ConnectInfo` after the acceptor had its turn.
pub fn use_forwarded_address<B>(mut request: Request<B>) -> Request<B> {
    if let Some(ForwardedAddress(address)) = request.extensions_mut().remove() {
        request.extensions_mut().insert(ConnectInfo(address));
    }
    request
}

#[cfg(test)]
pub(crate) mod tests {
    use tokio::{
        io::AsyncWriteExt,
        net::TcpListener,
        time::timeout,
    };

    use super::*;

    /// A version 2 header from `source`, with `extra` after the addresses.
    pub(crate) fn v2_header(command: u8, source: &str, extra: &[u8]) -> Vec<u8> {
        let source: SocketAddr = source.parse().unwrap();
        let (kind, mut body) = match source {
            SocketAddr::V4(a) => (0x11, [a.ip().octets(), [10, 0, 0, 1]].concat()),
            SocketAddr::V6(a) => (0x21, [a.ip().octets(), [1; 16]].concat()),
        };
        body.extend(source.port().to_be_bytes());
        body.extend(443u16.to_be_bytes());
        body.extend(extra);
        raw_v2(0x20 | command, kind, &body)
    }

    fn raw_v2(version_command: u8, kind: u8, body: &[u8]) -> Vec<u8> {
        let mut header = v2::PROTOCOL_PREFIX.to_vec();
        header.extend([version_command, kind]);
        header.extend((body.len() as u16).to_be_bytes());
        header.extend(body);
        header
    }

    async fn pair() -> (TcpStream, TcpStream) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let client = TcpStream::connect(listener.local_addr().unwrap()).await.unwrap();
        client.set_nodelay(true).unwrap();
        (client, listener.accept().await.unwrap().0)
    }

    /// What is read from `header`, sent in pieces of `size` bytes.
    async fn read(header: &[u8], size: usize) -> Result<Option<SocketAddr>, &'static str> {
        const AFTER: &[u8] = b"\n\r\n after the header";
        let (mut client, mut server) = pair().await;
        let bytes = [header, AFTER].concat();
        let sender = tokio::spawn(async move {
            for piece in bytes.chunks(size) {
                // The reader may have given up already.
                if client.write_all(piece).await.is_err() {
                    break;
                }
                tokio::task::yield_now().await;
            }
            client
        });
        let result = timeout(Duration::from_secs(5), read_header(&mut server)).await.expect("ends");
        if result.is_ok() {
            let mut rest = vec![0; AFTER.len()];
            server.read_exact(&mut rest).await.unwrap();
            assert_eq!(rest, AFTER, "read past the header");
        }
        drop(sender.await.unwrap());
        result
    }

    #[tokio::test]
    async fn both_versions_and_families_are_read_whole_or_in_pieces() {
        let longest = "ffff:ffff:ffff:ffff:ffff:ffff:ffff:ffff";
        let unknown = format!("PROXY UNKNOWN {longest} {longest} 65535 65535\r\n");
        assert_eq!(unknown.len(), V1_MAX_LENGTH);
        let v4 = "198.51.100.20:51000";
        let v6 = "[2001:db8::7]:51000";
        let cases = [
            (b"PROXY TCP4 198.51.100.20 10.0.0.1 51000 443\r\n".to_vec(), Some(v4)),
            (b"PROXY TCP6 2001:db8::7 2001:db8::1 51000 443\r\n".to_vec(), Some(v6)),
            (b"PROXY UNKNOWN\r\n".to_vec(), None),
            (unknown.into_bytes(), None),
            (v2_header(1, v4, &[]), Some(v4)),
            (v2_header(1, v6, &[]), Some(v6)),
            (v2_header(1, v4, &[0x04, 0, 200].iter().copied().chain([7; 200]).collect::<Vec<_>>()), Some(v4)),
            (v2_header(1, v4, &[0; V2_MAX_LENGTH - 28]), Some(v4)),
            // The proxy's own connection, with and without addresses.
            (v2_header(0, v4, &[]), None),
            (raw_v2(0x20, 0, &[]), None),
            // A visitor on a Unix socket has no address.
            (raw_v2(0x21, 0x31, &[0; 216]), None),
        ];
        for (header, expected) in cases {
            let expected = expected.map(|address| address.parse().unwrap());
            for size in [1, 7, usize::MAX] {
                let text = String::from_utf8_lossy(&header);
                assert_eq!(read(&header, size).await, Ok(expected), "{text:?} by {size}");
            }
        }
    }

    #[tokio::test]
    async fn missing_and_broken_headers_are_told_apart() {
        let v4 = "198.51.100.20:51000";
        let mut wrong_signature = v2_header(1, v4, &[]);
        wrong_signature[11] = b'X';
        let cases = [
            (b"GET / HTTP/1.1\r\nhost: a.test\r\n\r\n".to_vec(), MISSING),
            (b"POST / HTTP/1.1\r\n".to_vec(), MISSING),
            (vec![0x16, 0x03, 0x01, 0x02, 0x00, 0x01, 0x00, 0x01, 0xfc, 0x03, 0x03, 0x01], MISSING),
            (wrong_signature, MISSING),
            (b"PROXY TCP4 198.51.100.20 10.0.0.1 51000\r\n".to_vec(), INVALID),
            (b"PROXY TCP4 198.51.100.20 10.0.0.1 51000 443\n".to_vec(), INVALID),
            (b"PROXY TCP4 198.51.100.256 10.0.0.1 51000 443\r\n".to_vec(), INVALID),
            (b"PROXY TCP4 2001:db8::7 2001:db8::1 51000 443\r\n".to_vec(), INVALID),
            (b"PROXY TCP4 198.51.100.20 10.0.0.1 51000 70000\r\n".to_vec(), INVALID),
            (b"PROXY UDP4 198.51.100.20 10.0.0.1 51000 443\r\n".to_vec(), INVALID),
            ([&b"PROXY UNKNOWN "[..], &[b'x'; 200], b"\r\n"].concat(), INVALID),
            (v2_header(1, v4, &[0; V2_MAX_LENGTH - 27]), INVALID),
            (raw_v2(0x11, 0x11, &[0; 12]), INVALID),
            (raw_v2(0x22, 0x11, &[0; 12]), INVALID),
            (raw_v2(0x21, 0x11, &[0; 11]), INVALID),
        ];
        for (header, expected) in cases {
            for size in [1, usize::MAX] {
                let text = String::from_utf8_lossy(&header);
                assert_eq!(read(&header, size).await, Err(expected), "{text:?} by {size}");
            }
        }
    }

    #[tokio::test]
    async fn half_a_header_waits_until_the_connection_ends() {
        for header in [b"PROXY TCP4 198.51.100".to_vec(), v2_header(1, "[::1]:1", &[])] {
            for length in [0, 3, 14, header.len() - 1] {
                let (mut client, mut server) = pair().await;
                client.write_all(&header[..length]).await.unwrap();
                let mut reading = Box::pin(read_header(&mut server));
                assert!(timeout(Duration::from_millis(50), &mut reading).await.is_err());
                drop(client);
                let ended = timeout(Duration::from_secs(2), reading).await.expect("ends");
                assert_eq!(ended, Err(CLOSED));
            }
        }
    }

    #[test]
    fn turning_it_on_needs_trusted_proxies() {
        let new = |proxy_protocol, proxies: &[&str]| {
            let trusted_proxies = proxies.iter().map(|p| p.to_string()).collect();
            ProxyProtocol::new(&Network { trusted_proxies, proxy_protocol }, &Tls::default())
        };
        assert!(new(false, &[]).unwrap().is_none());
        assert!(new(false, &["10.0.0.0/8"]).unwrap().is_none());
        assert!(new(true, &["10.0.0.0/8"]).unwrap().is_some());
        let error = new(true, &[]).unwrap_err().to_string();
        assert!(error.contains("network.proxy_protocol") && error.contains("network.trusted_proxies"));
    }

    #[tokio::test]
    async fn every_result_is_exposed_at_metrics() {
        use axum::response::IntoResponse;
        use http_body_util::BodyExt;

        lazy_static::initialize(&HEADERS);
        let response = crate::core::metrics_endpoint::metrics_handler().await.into_response();
        let body = response.into_body().collect().await.unwrap().to_bytes();
        let body = String::from_utf8(body.to_vec()).unwrap();
        for result in RESULTS {
            assert!(body.contains(&format!("click_router_proxy_headers_total{{result=\"{result}\"}}")));
        }
    }

    pub(crate) fn count(result: &str) -> u64 {
        HEADERS.with_label_values(&[result]).get()
    }
}
