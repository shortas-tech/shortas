use std::time::Duration;

use reqwest::{RequestBuilder, StatusCode};
use tokio::sync::Semaphore;

/// Queries this process runs at once; the others wait. One dashboard page can
/// ask for more than 50. ClickHouse refuses queries above
/// `max_concurrent_queries` (tuning.xml), which has to fit every copy of this
/// service (6 at most on AWS) and the services that write.
const MAX_QUERIES: usize = 8;

/// Longest a query may take, so that a stuck one gives up its place.
const QUERY_TIMEOUT: Duration = Duration::from_secs(30);

static QUERIES: Semaphore = Semaphore::const_new(MAX_QUERIES);

/// Sends a query when it is its turn and reads the whole answer.
pub async fn send(request: RequestBuilder) -> anyhow::Result<(StatusCode, String)> {
    let _turn = QUERIES.acquire().await?;
    let response = request.timeout(QUERY_TIMEOUT).send().await?;
    Ok((response.status(), response.text().await?))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{
        atomic::{AtomicUsize, Ordering::SeqCst},
        Arc,
    };
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    #[tokio::test]
    async fn queries_above_the_limit_wait_for_their_turn() {
        let (running, most) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)));
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let counts = (running, most.clone());
        tokio::spawn(async move {
            loop {
                let (mut socket, _) = listener.accept().await.unwrap();
                let (running, most) = counts.clone();
                tokio::spawn(async move {
                    let _ = socket.read(&mut [0; 4096]).await;
                    most.fetch_max(running.fetch_add(1, SeqCst) + 1, SeqCst);
                    tokio::time::sleep(Duration::from_millis(20)).await;
                    running.fetch_sub(1, SeqCst);
                    let answer = "HTTP/1.1 200 OK\r\ncontent-length: 2\r\nconnection: close\r\n\r\nok";
                    let _ = socket.write_all(answer.as_bytes()).await;
                });
            }
        });
        let http = reqwest::Client::new();
        let answers = futures::future::join_all((0..60).map(|_| send(http.get(&url)))).await;
        assert!(answers.into_iter().all(|a| a.unwrap() == (StatusCode::OK, "ok".into())));
        assert_eq!(most.load(SeqCst), MAX_QUERIES);
    }
}
