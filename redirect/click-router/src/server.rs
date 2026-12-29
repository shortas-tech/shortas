//! The public HTTP and HTTPS ports.

use std::{io, net::SocketAddr};

use axum::Router;
use axum_server::{Control, Handle};
use shortas_common::shutdown::ShutdownSettings;
use tokio::net::TcpListener;
use tokio_util::sync::CancellationToken;

use crate::adapters::tls::SniAcceptor;

/// Serves `app` on both ports until `stop` is cancelled. Then accepts new
/// requests for a while longer and finishes the open ones, each within its
/// limit.
pub async fn serve(
    http: TcpListener,
    https: TcpListener,
    acceptor: SniAcceptor,
    app: Router,
    stop: &CancellationToken,
    settings: &ShutdownSettings,
) -> io::Result<()> {
    let app = app.into_make_service_with_connect_info::<SocketAddr>();
    let control = Control::new();
    let http = axum_server::from_tcp(http.into_std()?)?
        .handle(Handle::with_control(control.clone()))
        .serve(app.clone());
    let https = axum_server::from_tcp(https.into_std()?)?
        .handle(Handle::with_control(control.clone()))
        .acceptor(acceptor)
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
    use std::time::Duration;

    use axum::routing::get;
    use tokio::{
        task::JoinHandle,
        time::{sleep, timeout, Instant},
    };

    use super::*;
    use crate::settings::Tls;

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
        let server = tokio::spawn(async move { serve(http, https, acceptor, app, &token, &settings).await });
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
}
