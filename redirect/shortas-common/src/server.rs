//! Serving HTTP until asked to stop.

use salvo::{conn::Acceptor, prelude::*};
use tokio_util::sync::CancellationToken;

use crate::shutdown::ShutdownSettings;

/// Answers whether load balancers should send requests here. It asks no other
/// service: if it did, an outage of one would take every copy out of use.
struct Readiness(CancellationToken);

#[async_trait]
impl Handler for Readiness {
    async fn handle(&self, _: &mut Request, _: &mut Depot, res: &mut Response, _: &mut FlowCtrl) {
        if self.0.is_cancelled() {
            res.status_code(StatusCode::SERVICE_UNAVAILABLE);
            res.render(Json(serde_json::json!({ "status": "stopping" })));
        } else {
            res.render(Json(serde_json::json!({ "status": "ready" })));
        }
    }
}

/// Serves `router`, and the readiness check at `ready_path`, until `stop` is
/// cancelled. Then the check fails, new requests are accepted for a while
/// longer, and open ones are finished, each within its limit.
pub async fn serve(
    acceptor: impl Acceptor,
    router: Router,
    ready_path: &str,
    stop: &CancellationToken,
    settings: &ShutdownSettings,
) {
    let router = router.unshift(Router::with_path(ready_path).get(Readiness(stop.clone())));
    let server = Server::new(acceptor);
    let handle = server.handle();
    let stopping = async {
        stop.cancelled().await;
        tokio::time::sleep(settings.accept()).await;
        handle.stop_graceful(settings.requests());
        std::future::pending::<()>().await
    };
    tokio::select! {
        _ = server.serve(router) => {}
        _ = stopping => {}
    }
}

#[cfg(test)]
mod tests {
    use std::{net::SocketAddr, time::Duration};

    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        net::TcpStream,
        task::JoinHandle,
        time::{sleep, timeout, Instant},
    };

    use super::*;

    #[handler]
    async fn slow() -> &'static str {
        sleep(Duration::from_millis(600)).await;
        "finished"
    }

    #[handler]
    async fn endless() {
        std::future::pending::<()>().await
    }

    #[handler]
    async fn alive() -> &'static str {
        "alive"
    }

    async fn start(settings: ShutdownSettings) -> (SocketAddr, CancellationToken, JoinHandle<()>) {
        let acceptor = TcpListener::new("127.0.0.1:0").bind().await;
        let address = acceptor.holdings()[0].local_addr.clone().into_std().unwrap();
        let router = Router::new()
            .push(Router::with_path("slow").get(slow))
            .push(Router::with_path("endless").get(endless))
            .push(Router::with_path("public/health").get(alive));
        let stop = CancellationToken::new();
        let token = stop.clone();
        let server = tokio::spawn(async move { serve(acceptor, router, "public/ready", &token, &settings).await });
        (address, stop, server)
    }

    async fn send(address: SocketAddr, path: &str) -> TcpStream {
        let mut stream = TcpStream::connect(address).await.unwrap();
        let request = format!("GET {path} HTTP/1.1\r\nHost: test\r\nConnection: close\r\n\r\n");
        stream.write_all(request.as_bytes()).await.unwrap();
        stream
    }

    async fn answer(mut stream: TcpStream) -> String {
        let mut text = String::new();
        let _ = stream.read_to_string(&mut text).await;
        text
    }

    async fn get(address: SocketAddr, path: &str) -> String {
        answer(send(address, path).await).await
    }

    #[tokio::test]
    async fn open_requests_are_finished() {
        let (address, stop, server) = start(ShutdownSettings::default()).await;
        assert!(get(address, "/public/ready").await.starts_with("HTTP/1.1 200"));

        let open = send(address, "/slow").await;
        sleep(Duration::from_millis(200)).await;
        stop.cancel();

        assert!(answer(open).await.ends_with("finished"));
        timeout(Duration::from_secs(2), server).await.expect("stops once it has nothing to do").unwrap();
        assert!(TcpStream::connect(address).await.is_err());
    }

    #[tokio::test]
    async fn requests_are_accepted_while_load_balancers_notice() {
        let (address, stop, server) = start(ShutdownSettings { accept_seconds: 1, ..Default::default() }).await;
        assert!(get(address, "/public/ready").await.starts_with("HTTP/1.1 200"));
        stop.cancel();

        assert!(get(address, "/public/ready").await.starts_with("HTTP/1.1 503"));
        assert!(get(address, "/public/health").await.starts_with("HTTP/1.1 200"));
        assert!(get(address, "/slow").await.ends_with("finished"));
        timeout(Duration::from_secs(3), server).await.expect("stops").unwrap();
    }

    #[tokio::test]
    async fn a_request_that_never_ends_is_cut_at_the_limit() {
        let (address, stop, server) = start(ShutdownSettings { request_seconds: 1, ..Default::default() }).await;
        let _open = send(address, "/endless").await;
        sleep(Duration::from_millis(200)).await;

        let stopped = Instant::now();
        stop.cancel();
        timeout(Duration::from_secs(3), server).await.expect("stops").unwrap();
        assert!(stopped.elapsed() >= Duration::from_secs(1));
    }

    #[tokio::test]
    async fn an_idle_connection_does_not_delay_the_stop() {
        let (address, stop, server) = start(ShutdownSettings::default()).await;
        let mut idle = TcpStream::connect(address).await.unwrap();
        idle.write_all(b"GET /public/health HTTP/1.1\r\nHost: test\r\n\r\n").await.unwrap();
        let mut some = [0; 16];
        idle.read_exact(&mut some).await.unwrap();

        stop.cancel();
        timeout(Duration::from_secs(2), server).await.expect("stops").unwrap();
    }
}
