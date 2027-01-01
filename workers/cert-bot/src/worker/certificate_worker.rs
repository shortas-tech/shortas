use anyhow::{Context, Result};
use chrono::Utc;
use instant_acme::{Account, AuthorizationStatus, ChallengeType, Identifier, NewAccount, NewOrder, OrderStatus as AcmeOrderStatus};
use shortas_common::shutdown::CancellationToken;
use rcgen::{CertificateParams, DistinguishedName, KeyPair};
use std::sync::Arc;
use tokio::time::{interval, Duration};
use tracing::{error, info, warn};

use crate::adapters::click_router_api::{certificate_expiry, ClickRouterApiClient};
use crate::adapters::rabbitmq::CertificateReport;
use crate::adapters::OrderStoreType;
use crate::core::{CertificateReporter, OrderStore};
use crate::model::{CertificateOrder, OrderStatus};
use crate::settings::Settings;

/// Long enough for a short outage, such as of the certificate authority, to end
/// before the attempts are used up.
const RETRY_AFTER: chrono::Duration = chrono::Duration::minutes(5);

/// The first wait for an account, which doubles after each attempt.
const ACCOUNT_RETRY_AFTER: Duration = Duration::from_secs(15);
const ACCOUNT_RETRY_AT_MOST: Duration = Duration::from_secs(300);

#[derive(serde::Serialize, serde::Deserialize)]
struct StoredAccount {
    directory_url: String,
    credentials: instant_acme::AccountCredentials,
}

pub struct CertificateWorker {
    settings: Settings,
    order_store: OrderStoreType,
    api_client: Arc<ClickRouterApiClient>,
    account: Option<Account>,
    reporter: Arc<dyn CertificateReporter>,
}

impl CertificateWorker {
    pub async fn new(
        settings: Settings,
        order_store: OrderStoreType,
        reporter: Arc<dyn CertificateReporter>,
    ) -> Result<Self> {
        let api_client = Arc::new(ClickRouterApiClient::new(&settings.click_router_api)?);

        Ok(Self {
            settings,
            order_store,
            api_client,
            account: None,
            reporter,
        })
    }

    /// Lets an order wait for its next attempt, or gives it up after the last.
    async fn attempt_failed(&self, order: &mut CertificateOrder, error: &anyhow::Error) {
        order.error_message = Some(format!("{:?}", error));
        order.retry_count += 1;
        order.updated_at = Utc::now();
        if order.retry_count >= order.max_retries {
            order.status = OrderStatus::Failed;
        } else {
            order.next_retry_at = Some(Utc::now() + RETRY_AFTER);
        }

        let _ = self.order_store.update_order(order).await;
        if order.status == OrderStatus::Failed {
            self.gave_up(order).await;
        }
    }

    /// Logs and reports an order that is over without a certificate.
    async fn gave_up(&self, order: &CertificateOrder) {
        // Alarms count these lines: see infra/aws/terraform/modules/platform/monitoring.tf.
        error!(
            domain = %order.domain,
            retries = order.retry_count,
            reason = order.error_message.as_deref().unwrap_or("unknown"),
            "Certificate order failed"
        );
        self.reporter.report(CertificateReport::Failed { domain_name: order.domain.clone() }).await;
    }

    /// Initialize ACME account.
    ///
    /// Credentials are persisted to `acme.account_key_path` so the same account
    /// survives restarts — ACME orders are scoped to the account that created
    /// them, so a fresh account per start orphans every in-flight order.
    async fn init_account(&mut self) -> Result<()> {
        let path = std::path::Path::new(&self.settings.acme.account_key_path);
        let directory_url = &self.settings.acme.directory_url;

        if let Some(account) = self.load_account(path, directory_url).await {
            info!("ACME account loaded from {}", path.display());
            self.account = Some(account);
            return Ok(());
        }

        info!("Creating new ACME account at {}", directory_url);

        let (account, credentials) = Account::builder()
            .context("ACME Account::builder failed")?
            .create(
                &NewAccount {
                    contact: &[&format!("mailto:{}", self.settings.acme.account_email)],
                    terms_of_service_agreed: true,
                    only_return_existing: false,
                },
                directory_url.clone(),
                None,
            )
            .await
            .context("ACME Account::create failed")?;

        let stored = StoredAccount {
            directory_url: directory_url.clone(),
            credentials,
        };
        if let Err(e) = Self::save_account(path, &stored) {
            warn!(
                "Failed to persist ACME account to {} (in-flight orders will be lost on restart): {:?}",
                path.display(),
                e
            );
        }

        self.account = Some(account);
        Ok(())
    }

    async fn load_account(&self, path: &std::path::Path, directory_url: &str) -> Option<Account> {
        let data = std::fs::read(path).ok()?;
        let stored: StoredAccount = match serde_json::from_slice(&data) {
            Ok(stored) => stored,
            Err(e) => {
                warn!("Ignoring unreadable ACME account file {}: {}", path.display(), e);
                return None;
            }
        };
        if stored.directory_url != directory_url {
            info!(
                "Stored ACME account is for {}, configured directory is {} — creating a new account",
                stored.directory_url, directory_url
            );
            return None;
        }
        match Account::builder().ok()?.from_credentials(stored.credentials).await {
            Ok(account) => Some(account),
            Err(e) => {
                warn!("Failed to restore ACME account from {}: {}", path.display(), e);
                None
            }
        }
    }

    fn save_account(path: &std::path::Path, stored: &StoredAccount) -> Result<()> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(path, serde_json::to_vec(stored)?)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))?;
        }
        Ok(())
    }

    /// Put an order back to Pending so the next tick creates a fresh ACME order.
    async fn restart_order(&self, order: &mut CertificateOrder, reason: &str) -> Result<()> {
        warn!("Restarting certificate order for domain {}: {}", order.domain, reason);
        order.status = OrderStatus::Pending;
        order.acme_order_url = None;
        order.error_message = Some(reason.to_string());
        order.updated_at = Utc::now();
        self.order_store.update_order(order).await?;
        Ok(())
    }

    /// Works on orders until `stop` is cancelled, and finishes the current one.
    pub async fn run(mut self, stop: CancellationToken) -> Result<()> {
        // The certificate authority may be away for a while. Stopping would also
        // stop the other workers, and make a release look broken.
        let mut wait = ACCOUNT_RETRY_AFTER;
        loop {
            match stop.run_until_cancelled(self.init_account()).await {
                Some(Ok(())) => break,
                Some(Err(e)) => error!("No ACME account yet, trying again in {}s: {:?}", wait.as_secs(), e),
                None => return Ok(()),
            }
            if stop.run_until_cancelled(tokio::time::sleep(wait)).await.is_none() {
                return Ok(());
            }
            wait = (wait * 2).min(ACCOUNT_RETRY_AT_MOST);
        }

        info!(
            "Certificate worker started (interval: {}s)",
            self.settings.worker.check_interval_seconds
        );

        let mut ticker = interval(Duration::from_secs(self.settings.worker.check_interval_seconds));

        loop {
            if stop.run_until_cancelled(ticker.tick()).await.is_none() {
                return Ok(());
            }

            // Process pending orders
            if let Err(e) = self.process_pending_orders(&stop).await {
                error!("Error processing pending orders: {}", e);
            }

            // Check challenge validation for orders waiting
            if let Err(e) = self.check_challenge_validation(&stop).await {
                error!("Error checking challenge validation: {}", e);
            }
        }
    }

    async fn process_pending_orders(&self, stop: &CancellationToken) -> Result<()> {
        let orders = self
            .order_store
            .get_due_orders(OrderStatus::Pending, self.settings.worker.batch_size)
            .await?;

        for mut order in orders {
            if stop.is_cancelled() {
                break;
            }
            info!("Processing pending order for domain: {}", order.domain);

            match self.process_order(&mut order).await {
                Ok(_) => {
                    info!("Order processed successfully for domain: {}", order.domain);
                }
                Err(e) => {
                    error!("Failed to process order for domain {}: {:?}", order.domain, e);
                    self.attempt_failed(&mut order, &e).await;
                }
            }
        }

        Ok(())
    }

    async fn process_order(&self, order: &mut CertificateOrder) -> Result<()> {
        let account = self.account.as_ref().ok_or_else(|| anyhow::anyhow!("ACME account not initialized"))?;

        // Create ACME order
        let identifier = Identifier::Dns(order.domain.clone());
        let mut acme_order = account
            .new_order(&NewOrder::new(&[identifier]))
            .await
            .context("ACME new_order failed")?;

        order.acme_order_url = Some(acme_order.url().to_string());

        // Get authorization (lazily fetched from the server on first access)
        let mut authorizations = acme_order.authorizations();
        let mut authz = authorizations
            .next()
            .await
            .ok_or_else(|| anyhow::anyhow!("No authorization found"))?
            .context("ACME authorizations() failed")?;

        // Find HTTP-01 challenge
        let mut challenge = authz
            .challenge(ChallengeType::Http01)
            .ok_or_else(|| anyhow::anyhow!("HTTP-01 challenge not available"))?;

        // Get key authorization
        let key_authorization = challenge.key_authorization().as_str().to_string();
        let token = challenge.token.clone();

        // Store challenge via click-router-api
        self.api_client
            .store_challenge(&order.domain, &token, &key_authorization)
            .await
            .context("store_challenge via click-router-api failed")?;

        info!("Challenge stored for domain: {}, token: {}", order.domain, token);

        // Tell ACME we're ready
        challenge
            .set_ready()
            .await
            .context("ACME set_ready failed")?;

        // Update order status
        order.status = OrderStatus::ChallengeCreated;
        order.updated_at = Utc::now();
        self.order_store.update_order(order).await?;

        Ok(())
    }

    async fn check_challenge_validation(&self, stop: &CancellationToken) -> Result<()> {
        let orders = self
            .order_store
            .get_due_orders(OrderStatus::ChallengeCreated, self.settings.worker.batch_size)
            .await?;

        for mut order in orders {
            if stop.is_cancelled() {
                break;
            }
            match self.check_and_finalize_order(&mut order).await {
                Ok(_) => {}
                Err(e) => {
                    error!("Error checking order for domain {}: {:?}", order.domain, e);
                    self.attempt_failed(&mut order, &e).await;
                }
            }
        }

        Ok(())
    }

    /// Deletes the challenges of an order that is over. A failure is only
    /// logged: the tokens are of no use to anyone.
    async fn delete_challenges(&self, acme_order: &mut instant_acme::Order, domain: &str) {
        let mut authorizations = acme_order.authorizations();
        while let Some(authorization) = authorizations.next().await {
            let result = match authorization {
                Ok(mut authorization) => match authorization.challenge(ChallengeType::Http01) {
                    Some(challenge) => self.api_client.delete_challenge(domain, &challenge.token).await,
                    None => continue,
                },
                Err(e) => Err(e.into()),
            };
            if let Err(e) = result {
                warn!("Deleting the challenge of {} failed: {:#}", domain, e);
            }
        }
    }

    async fn check_and_finalize_order(&self, order: &mut CertificateOrder) -> Result<()> {
        let account = self.account.as_ref().ok_or_else(|| anyhow::anyhow!("ACME account not initialized"))?;

        // Get the existing order
        let order_url = order.acme_order_url.as_ref().ok_or_else(|| anyhow::anyhow!("No ACME order URL"))?;
        let mut acme_order = match account.order(order_url.to_string()).await {
            Ok(acme_order) => acme_order,
            Err(e) => {
                // Typically "No order found for account ID": the order was
                // created by a different ACME account or has expired.
                return self
                    .restart_order(order, &format!("ACME order no longer retrievable: {}", e))
                    .await;
            }
        };

        // Check order status
        let acme_status = acme_order.state().status;

        match acme_status {
            AcmeOrderStatus::Ready => {
                info!("Order ready for finalization, domain: {}", order.domain);

                // Generate CSR
                let mut params = CertificateParams::default();
                params.distinguished_name = DistinguishedName::new();
                params.subject_alt_names = vec![rcgen::SanType::DnsName(order.domain.clone().try_into()?)];

                let key_pair = KeyPair::generate()?;
                let csr = params.serialize_request(&key_pair)?;

                // Finalize order
                acme_order.finalize_csr(csr.der()).await?;

                // Wait for certificate
                let cert_chain_pem = loop {
                    match acme_order.certificate().await? {
                        Some(cert) => break cert,
                        None => {
                            tokio::time::sleep(Duration::from_secs(1)).await;
                            continue;
                        }
                    }
                };

                // Store certificate via click-router-api
                let private_key_pem = key_pair.serialize_pem();
                self.api_client
                    .store_certificate(&order.domain, &private_key_pem, &cert_chain_pem)
                    .await?;

                self.delete_challenges(&mut acme_order, &order.domain).await;

                order.status = OrderStatus::Valid;
                order.updated_at = Utc::now();
                self.order_store.update_order(order).await?;

                info!("Certificate issued successfully for domain: {}", order.domain);
                match certificate_expiry(&cert_chain_pem) {
                    Some(expires_at) => {
                        let domain_name = order.domain.clone();
                        self.reporter.report(CertificateReport::Issued { domain_name, expires_at }).await;
                    }
                    None => warn!("Cannot read when the certificate of {} expires", order.domain),
                }
            }
            AcmeOrderStatus::Invalid => {
                self.delete_challenges(&mut acme_order, &order.domain).await;

                order.status = OrderStatus::Failed;
                order.error_message = Some("ACME order became invalid".into());
                order.updated_at = Utc::now();
                self.order_store.update_order(order).await?;

                self.gave_up(order).await;
            }
            AcmeOrderStatus::Pending => {
                // Check authorization status
                let mut authorizations = acme_order.authorizations();
                if let Some(result) = authorizations.next().await {
                    let authz = result.context("ACME authorizations() failed")?;
                    match authz.status {
                        AuthorizationStatus::Invalid => {
                            order.status = OrderStatus::Failed;
                            order.error_message = Some("Authorization invalid - challenge verification failed".into());
                            order.updated_at = Utc::now();
                            self.order_store.update_order(order).await?;

                            self.gave_up(order).await;
                        }
                        _ => {
                            // Still pending, will check again next iteration
                            info!("Order still pending for domain: {}", order.domain);
                        }
                    }
                }
            }
            AcmeOrderStatus::Valid => {
                // Already finalized, but the certificate's private key only
                // lived in memory during that attempt (e.g. storing it failed
                // or the bot restarted), so the certificate is unusable.
                self.restart_order(order, "ACME order already valid but private key was lost")
                    .await?;
            }
            _ => {
                // Processing or other state, will check again next iteration
                info!("Order in state {:?} for domain: {}", acme_status, order.domain);
            }
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::adapters::memory::MemoryOrderStore;
    use crate::worker::test_reporter::Reports;
    use instant_acme::{BodyWrapper, BytesResponse, HttpClient};
    use serde_json::{json, Value};
    use std::{future::Future, pin::Pin};
    use wiremock::matchers::{method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    const DOMAIN: &str = "go.example.com";

    /// Sends requests without their signed body, which the server ignores.
    struct Http(reqwest::Client);

    impl HttpClient for Http {
        fn request(
            &self,
            request: http::Request<BodyWrapper<bytes::Bytes>>,
        ) -> Pin<Box<dyn Future<Output = Result<BytesResponse, instant_acme::Error>> + Send>> {
            let sent = self.0.request(request.method().clone(), request.uri().to_string()).send();
            Box::pin(async move {
                let response = sent.await.map_err(|e| instant_acme::Error::Other(Box::new(e)))?;
                Ok(BytesResponse::from(http::Response::from(response)))
            })
        }
    }

    /// A certificate authority and a Click Router API in one, with an order
    /// and its authorization in these states.
    async fn server(order: &str, authorization: &str) -> MockServer {
        let server = MockServer::start().await;
        let uri = server.uri();
        let state = |status: &str| {
            json!({
                "status": status, "authorizations": [format!("{uri}/authorization")],
                "finalize": format!("{uri}/finalize"), "certificate": format!("{uri}/certificate"),
            })
        };
        let mut params = CertificateParams::new(vec![DOMAIN.to_string()]).unwrap();
        params.not_after = rcgen::date_time_ymd(2099, 2, 13);
        let certificate = params.self_signed(&KeyPair::generate().unwrap()).unwrap().pem();

        let answer = |body: Value| ResponseTemplate::new(200).set_body_json(body).insert_header("replay-nonce", "n");
        for (verb, at, response) in [
            (
                "GET",
                "/directory",
                answer(json!({
                    "newNonce": format!("{uri}/nonce"), "newAccount": format!("{uri}/account"), "newOrder": format!("{uri}/new-order"),
                })),
            ),
            ("HEAD", "/nonce", ResponseTemplate::new(200).insert_header("replay-nonce", "n")),
            ("POST", "/account", answer(json!({ "status": "valid" })).insert_header("location", format!("{uri}/account/1"))),
            ("POST", "/order", answer(state(order))),
            (
                "POST",
                "/authorization",
                answer(json!({ "status": authorization, "identifier": { "type": "dns", "value": DOMAIN }, "challenges": [] })),
            ),
            ("POST", "/finalize", answer(state("valid"))),
            ("POST", "/certificate", ResponseTemplate::new(200).set_body_string(certificate).insert_header("replay-nonce", "n")),
            ("POST", "/v1/certificates/go.example.com", ResponseTemplate::new(200)),
        ] {
            Mock::given(method(verb)).and(path(at)).respond_with(response).mount(&server).await;
        }
        server
    }

    /// Runs two rounds of the worker, one right after the other, with an order
    /// in `status` that is due, and returns the order and the reports.
    async fn rounds(server: &MockServer, status: OrderStatus, retries: u32) -> (CertificateOrder, Vec<CertificateReport>) {
        let config = concat!(env!("CARGO_MANIFEST_DIR"), "/config");
        let mut settings = Settings::new(Some("test"), Some(config)).unwrap();
        settings.click_router_api.base_url = server.uri();
        let store = Arc::new(MemoryOrderStore::default());
        let mut order = CertificateOrder::new(DOMAIN.into(), "u1".into(), 3);
        order.status = status;
        order.retry_count = retries;
        order.next_retry_at = (retries > 0).then(Utc::now);
        order.acme_order_url = Some(format!("{}/order", server.uri()));
        store.store_order(&order).await.unwrap();

        let reports = Arc::new(Reports::default());
        let mut worker =
            CertificateWorker::new(settings, OrderStoreType::Test(store.clone()), reports.clone()).await.unwrap();
        let new = NewAccount { contact: &[], terms_of_service_agreed: true, only_return_existing: false };
        let (account, _) = Account::builder_with_http(Box::new(Http(reqwest::Client::new())))
            .create(&new, format!("{}/directory", server.uri()), None)
            .await
            .unwrap();
        worker.account = Some(account);

        let stop = CancellationToken::new();
        for _ in 0..2 {
            worker.process_pending_orders(&stop).await.unwrap();
            worker.check_challenge_validation(&stop).await.unwrap();
        }
        let order = store.get_order(&order.order_id).await.unwrap().unwrap();
        (order, reports.taken())
    }

    #[tokio::test]
    async fn an_unreachable_authority_does_not_stop_the_worker() {
        shortas_common::install_crypto_provider();
        let config = concat!(env!("CARGO_MANIFEST_DIR"), "/config");
        let mut settings = Settings::new(Some("test"), Some(config)).unwrap();
        settings.acme.directory_url = "http://127.0.0.1:9/directory".into();
        settings.acme.account_key_path = "/nonexistent/account.key".into();
        let store = OrderStoreType::Test(Arc::new(MemoryOrderStore::default()));
        let worker = CertificateWorker::new(settings, store, Arc::new(Reports::default())).await.unwrap();

        let stop = CancellationToken::new();
        let running = tokio::spawn(worker.run(stop.clone()));
        tokio::time::sleep(Duration::from_secs(2)).await;
        assert!(!running.is_finished());
        stop.cancel();
        tokio::time::timeout(Duration::from_secs(1), running).await.unwrap().unwrap().unwrap();
    }

    fn failed() -> Vec<CertificateReport> {
        vec![CertificateReport::Failed { domain_name: DOMAIN.into() }]
    }

    #[tokio::test]
    async fn a_stored_certificate_is_reported_with_its_expiry() {
        shortas_common::install_crypto_provider();
        let (order, reports) = rounds(&server("ready", "valid").await, OrderStatus::ChallengeCreated, 0).await;
        assert_eq!(order.status, OrderStatus::Valid, "{:?}", order.error_message);
        let expires_at = "2099-02-13T00:00:00Z".parse().unwrap();
        assert_eq!(reports, [CertificateReport::Issued { domain_name: DOMAIN.into(), expires_at }]);
    }

    #[tokio::test]
    async fn a_refused_order_or_authorization_is_reported_as_failed() {
        shortas_common::install_crypto_provider();
        for (acme_order, authorization) in [("invalid", "invalid"), ("pending", "invalid")] {
            let server = server(acme_order, authorization).await;
            let (order, reports) = rounds(&server, OrderStatus::ChallengeCreated, 0).await;
            assert_eq!((order.status, reports), (OrderStatus::Failed, failed()), "{acme_order}");
        }
    }

    /// The server knows no new orders and refuses to store certificates, so
    /// both steps end with an error.
    #[tokio::test]
    async fn a_failed_attempt_waits_for_the_next_and_only_the_last_is_reported() {
        shortas_common::install_crypto_provider();
        let server = server("ready", "valid").await;
        for at in ["POST", "PUT"] {
            Mock::given(method(at))
                .and(path("/v1/certificates/go.example.com"))
                .respond_with(ResponseTemplate::new(500))
                .with_priority(1)
                .mount(&server)
                .await;
        }
        for status in [OrderStatus::Pending, OrderStatus::ChallengeCreated] {
            let (order, reports) = rounds(&server, status.clone(), 0).await;
            assert_eq!((order.status, order.retry_count, reports), (status.clone(), 1, vec![]));
            let wait = order.next_retry_at.unwrap() - Utc::now();
            assert!(wait > RETRY_AFTER - chrono::Duration::minutes(1) && wait <= RETRY_AFTER, "{wait}");
            let (order, reports) = rounds(&server, status, 2).await;
            assert_eq!((order.status, reports), (OrderStatus::Failed, failed()));
        }
    }

    #[tokio::test]
    async fn an_order_that_waits_is_not_reported() {
        shortas_common::install_crypto_provider();
        let (order, reports) = rounds(&server("pending", "pending").await, OrderStatus::ChallengeCreated, 0).await;
        assert_eq!((order.status, reports), (OrderStatus::ChallengeCreated, vec![]));
    }
}
