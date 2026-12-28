use anyhow::Result;
use axum::{body::Body, response::Response};
use http::{Method, Request, Uri};
use hyper_rustls::{HttpsConnector, HttpsConnectorBuilder};
use hyper_util::client::legacy::{connect::HttpConnector, Client};
use hyper_util::rt::TokioExecutor;

/// Fetches the pages Click Router shows itself (start, not found and blocked)
/// from the `pages` service. It sends nothing from the visitor's request: the
/// caller gives the full address. Connections are reused.
pub struct PageClient {
    inner: Client<HttpsConnector<HttpConnector>, Body>,
}

impl Default for PageClient {
    fn default() -> Self {
        let https = HttpsConnectorBuilder::new()
            .with_provider_and_native_roots(rustls::crypto::aws_lc_rs::default_provider())
            .expect("no native root CA certificates found")
            .https_or_http()
            .enable_all_versions()
            .build();
        Self {
            inner: Client::builder(TokioExecutor::new()).build(https),
        }
    }
}

impl PageClient {
    pub async fn get(&self, url: &Uri) -> Result<Response> {
        let request = Request::builder()
            .method(Method::GET)
            .uri(url.clone())
            .body(Body::empty())?;

        let response = self
            .inner
            .request(request)
            .await
            .map_err(|e| anyhow::anyhow!("request to {} failed: {}", url, e))?;

        Ok(response.map(Body::new))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wiremock::{
        matchers::{method, path, query_param},
        Mock, MockServer, ResponseTemplate,
    };

    #[tokio::test]
    async fn should_fetch_the_page() {
        let _ = rustls::crypto::CryptoProvider::install_default(
            rustls::crypto::aws_lc_rs::default_provider(),
        );
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/index"))
            .and(query_param("domain", "a b"))
            .respond_with(ResponseTemplate::new(200).set_body_string("start page"))
            .mount(&server)
            .await;

        let url = format!("{}/index?domain=a%20b", server.uri()).parse().unwrap();
        let response = PageClient::default().get(&url).await.unwrap();

        assert_eq!(response.status(), 200);
        let body = axum::body::to_bytes(response.into_body(), 1024).await.unwrap();
        assert_eq!(&body[..], b"start page");
    }
}
