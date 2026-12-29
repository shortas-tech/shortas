//! The public HTTP and HTTPS ports.

use std::{io, net::SocketAddr};

use axum::Router;
use axum_server::{accept::DefaultAcceptor, Control, Handle};
use shortas_common::shutdown::ShutdownSettings;
use tokio::net::TcpListener;
use tokio_util::sync::CancellationToken;
use tower::util::MapRequestLayer;

use crate::adapters::{
    proxy_protocol::{use_forwarded_address, ProxyAcceptor, ProxyProtocol},
    tls::SniAcceptor,
};

/// Serves `app` on both ports until `stop` is cancelled. Then accepts new
/// requests for a while longer and finishes the open ones, each within its
/// limit.
pub async fn serve(
    http: TcpListener,
    https: TcpListener,
    acceptor: SniAcceptor,
    proxy_protocol: Option<ProxyProtocol>,
    app: Router,
    stop: &CancellationToken,
    settings: &ShutdownSettings,
) -> io::Result<()> {
    let app = match proxy_protocol {
        Some(_) => app.layer(MapRequestLayer::new(use_forwarded_address)),
        None => app,
    };
    let app = app.into_make_service_with_connect_info::<SocketAddr>();
    let control = Control::new();
    let http = axum_server::from_tcp(http.into_std()?)?
        .handle(Handle::with_control(control.clone()))
        .acceptor(ProxyAcceptor::new(DefaultAcceptor, proxy_protocol.clone()))
        .serve(app.clone());
    let https = axum_server::from_tcp(https.into_std()?)?
        .handle(Handle::with_control(control.clone()))
        .acceptor(ProxyAcceptor::new(acceptor, proxy_protocol))
        .serve(app);
    let stopping = async {
        stop.cancelled().await;
        tokio::time::sleep(settings.accept()).await;
        control.graceful_shutdown(Some(settings.requests()));
        std::future::pending::<()>().await
    };
    tokio::select! {
        result = async { tokio::try_join!(http, https) } => result.map(|_| ()),
        _ = stopping => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use std::{
        sync::{
            atomic::{AtomicUsize, Ordering},
            Arc,
        },
        time::Duration,
    };

    use axum::{extract::ConnectInfo, routing::get};
    use http::HeaderMap;
    use tokio::{
        io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt},
        net::TcpStream,
        task::JoinHandle,
        time::{sleep, timeout, Instant},
    };

    use super::*;
    use crate::{
        adapters::{
            proxy_protocol::tests::{count, v2_header},
            tls::tests::handshake,
        },
        core::client_address::TrustedProxies,
        settings::{Network, Tls},
    };

    struct Running {
        urls: [String; 2],
        stop: CancellationToken,
        server: JoinHandle<io::Result<()>>,
        client: reqwest::Client,
    }

    impl Running {
        /// Requests `path` on both ports, and returns once they are open.
        async fn open(&self, path: &str) -> Vec<JoinHandle<reqwest::Result<String>>> {
            let open = self.urls.iter().map(|url| {
                let request = self.client.get(format!("{url}{path}"));
                tokio::spawn(async move { request.send().await?.text().await })
            });
            let open = open.collect();
            sleep(Duration::from_millis(300)).await;
            open
        }
    }

    async fn start(settings: ShutdownSettings) -> Running {
        let app = Router::new()
            .route("/quick", get(|| async { "quick" }))
            .route("/slow", get(|| async { sleep(Duration::from_millis(900)).await; "finished" }))
            .route("/endless", get(|| std::future::pending::<&'static str>()));
        let http = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let https = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let urls = [
            format!("http://{}", http.local_addr().unwrap()),
            format!("https://{}", https.local_addr().unwrap()),
        ];
        let acceptor = SniAcceptor::new(&Tls::default(), None).unwrap();
        let stop = CancellationToken::new();
        let token = stop.clone();
        let server = tokio::spawn(async move { serve(http, https, acceptor, None, app, &token, &settings).await });
        shortas_common::install_crypto_provider();
        let client = reqwest::Client::builder().danger_accept_invalid_certs(true).build().unwrap();
        Running { urls, stop, server, client }
    }

    #[tokio::test]
    async fn requests_open_on_either_port_are_answered() {
        let running = start(ShutdownSettings::default()).await;
        let open = running.open("/slow").await;
        running.stop.cancel();
        for request in open {
            assert_eq!(request.await.unwrap().unwrap(), "finished");
        }
        timeout(Duration::from_secs(2), running.server).await.expect("stops when done").unwrap().unwrap();
        for url in &running.urls {
            assert!(running.client.get(format!("{url}/quick")).send().await.unwrap_err().is_connect());
        }
    }

    #[tokio::test]
    async fn new_requests_are_accepted_for_the_configured_time() {
        let running = start(ShutdownSettings { accept_seconds: 1, ..Default::default() }).await;
        running.stop.cancel();
        sleep(Duration::from_millis(500)).await;
        for request in running.open("/quick").await {
            assert_eq!(request.await.unwrap().unwrap(), "quick");
        }
        timeout(Duration::from_secs(2), running.server).await.expect("stops").unwrap().unwrap();
    }

    #[tokio::test]
    async fn a_request_that_never_ends_is_cut_at_the_limit() {
        let running = start(ShutdownSettings { request_seconds: 1, ..Default::default() }).await;
        let open = running.open("/endless").await;
        let stopped = Instant::now();
        running.stop.cancel();
        timeout(Duration::from_secs(3), running.server).await.expect("stops").unwrap().unwrap();
        assert!(stopped.elapsed() >= Duration::from_secs(1));
        for request in open {
            assert!(request.await.unwrap().is_err());
        }
    }

    const VISITOR: &str = "198.51.100.20:51000";

    /// Both ports, and the number of requests that reached the application.
    async fn behind_proxy(proxy_protocol: bool, trusted: &str) -> ([SocketAddr; 2], Arc<AtomicUsize>) {
        let network = Network { trusted_proxies: vec![trusted.into()], proxy_protocol };
        let proxies = TrustedProxies::parse(&network.trusted_proxies).unwrap();
        let requests = Arc::new(AtomicUsize::new(0));
        let counter = requests.clone();
        // The address as clicks and conversions determine it.
        let app = Router::new().route(
            "/",
            get(|ConnectInfo(peer): ConnectInfo<SocketAddr>, headers: HeaderMap| async move {
                counter.fetch_add(1, Ordering::SeqCst);
                proxies.client_address(peer.ip(), &headers).to_string()
            }),
        );
        let http = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let https = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let ports = [http.local_addr().unwrap(), https.local_addr().unwrap()];
        let tls = Tls { handshake_timeout_seconds: 1, ..Default::default() };
        let acceptor = SniAcceptor::new(&tls, None).unwrap();
        let protocol = ProxyProtocol::new(&network, &tls).unwrap();
        tokio::spawn(async move {
            let stop = CancellationToken::new();
            serve(http, https, acceptor, protocol, app, &stop, &ShutdownSettings::default()).await
        });
        (ports, requests)
    }

    /// Sends `header`, then two requests on the connection. Returns the
    /// address the service saw, or `None` if it refused the connection.
    async fn visit(port: SocketAddr, https: bool, header: &[u8], forwarded: &str) -> Option<String> {
        async fn requests<T: AsyncRead + AsyncWrite + Unpin>(mut stream: T, forwarded: &str) -> Option<String> {
            let mut answers = String::new();
            let request = |connection: &str| {
                format!("GET / HTTP/1.1\r\nhost: a.test\r\nx-forwarded-for: {forwarded}\r\nconnection: {connection}\r\n\r\n")
            };
            let both = request("keep-alive") + &request("close");
            stream.write_all(both.as_bytes()).await.ok()?;
            let _ = stream.read_to_string(&mut answers).await;
            if answers.starts_with("HTTP/1.1 400") {
                return None;
            }
            let addresses: Vec<_> = answers.split("\r\n\r\n").skip(1).collect();
            let address = addresses.first()?.split("HTTP/1.1").next()?;
            assert_eq!(addresses.len(), 2, "{answers}");
            assert_eq!(addresses[1], address, "the same for every request");
            Some(address.to_string())
        }
        let visit = async {
            let mut stream = TcpStream::connect(port).await.unwrap();
            stream.write_all(header).await.unwrap();
            if https {
                requests(handshake(stream, None, b"http/1.1").await.ok()?, forwarded).await
            } else {
                requests(stream, forwarded).await
            }
        };
        timeout(Duration::from_secs(5), visit).await.expect("answered or closed")
    }

    #[tokio::test]
    async fn trusted_proxies_name_the_visitor_on_both_ports() {
        let (ports, _) = behind_proxy(true, "127.0.0.0/8").await;
        let v1 = b"PROXY TCP6 2001:db8::7 2001:db8::1 51000 443\r\n".to_vec();
        for (port, https) in ports.into_iter().zip([false, true]) {
            let visitor = visit(port, https, &v2_header(1, VISITOR, &[]), "8.8.4.4").await;
            assert_eq!(visitor.as_deref(), Some("198.51.100.20"), "a forged header is ignored");
            assert_eq!(visit(port, https, &v1, "8.8.4.4").await.as_deref(), Some("2001:db8::7"));
            let own = visit(port, https, &v2_header(0, VISITOR, &[]), "").await;
            assert_eq!(own.as_deref(), Some("127.0.0.1"), "a check by the proxy itself");
            // A header proxy behind the TCP one.
            let chain = visit(port, https, &v2_header(1, "127.0.0.9:1", &[]), "8.8.4.4").await;
            assert_eq!(chain.as_deref(), Some("8.8.4.4"));
        }
    }

    #[tokio::test]
    async fn trusted_proxies_without_a_valid_header_are_refused() {
        let (ports, requests) = behind_proxy(true, "127.0.0.0/8").await;
        for (port, https) in ports.into_iter().zip([false, true]) {
            let before = (count("missing"), count("invalid"));
            assert_eq!(visit(port, https, b"", "8.8.4.4").await, None);
            assert_eq!(visit(port, https, b"PROXY TCP4 nobody\r\n", "8.8.4.4").await, None);
            assert!(count("missing") > before.0 && count("invalid") > before.1);
        }
        assert_eq!(requests.load(Ordering::SeqCst), 0);
    }

    #[tokio::test]
    async fn half_a_header_is_cut_at_the_limit_and_delays_nobody() {
        let (ports, requests) = behind_proxy(true, "127.0.0.0/8").await;
        for (port, https) in ports.into_iter().zip([false, true]) {
            let before = count("timeout");
            let started = Instant::now();
            let header = v2_header(1, VISITOR, &[]);
            let mut stuck = TcpStream::connect(port).await.unwrap();
            stuck.write_all(&header[..header.len() / 2]).await.unwrap();
            assert!(visit(port, https, &header, "").await.is_some());
            assert!(started.elapsed() < Duration::from_millis(900), "waited for the other");

            let mut answer = vec![];
            let _ = timeout(Duration::from_secs(3), stuck.read_to_end(&mut answer)).await.expect("cut");
            assert!(answer.is_empty() && started.elapsed() >= Duration::from_secs(1));
            assert!(count("timeout") > before);
        }
        assert_eq!(requests.load(Ordering::SeqCst), 4);
    }

    #[tokio::test]
    async fn the_header_and_the_handshake_share_one_limit() {
        let (ports, _) = behind_proxy(true, "127.0.0.0/8").await;
        let mut stream = TcpStream::connect(ports[1]).await.unwrap();
        let started = Instant::now();
        sleep(Duration::from_millis(700)).await;
        stream.write_all(&v2_header(1, VISITOR, &[])).await.unwrap();
        let _ = timeout(Duration::from_secs(3), stream.read_to_end(&mut vec![])).await.expect("cut");
        let took = started.elapsed();
        assert!(took >= Duration::from_secs(1) && took < Duration::from_millis(1_500), "{took:?}");
    }

    #[tokio::test]
    async fn headers_from_others_or_while_turned_off_are_not_believed() {
        let header = v2_header(1, VISITOR, &[]);
        let text = b"PROXY TCP4 198.51.100.20 10.0.0.1 51000 443\r\n";
        for (on, trusted) in [(true, "10.0.0.0/8"), (false, "127.0.0.0/8")] {
            let (ports, requests) = behind_proxy(on, trusted).await;
            for (port, https) in ports.into_iter().zip([false, true]) {
                assert_eq!(visit(port, https, &header, "").await, None);
                assert_eq!(visit(port, https, text, "").await, None);
                assert_eq!(requests.load(Ordering::SeqCst), 0, "no click");
                let direct = visit(port, https, b"", "").await;
                assert_eq!(direct.as_deref(), Some("127.0.0.1"));
                requests.store(0, Ordering::SeqCst);
            }
        }
    }
}
