//! Application settings and configuration.

use config::{Config, ConfigError, Environment, File};
use serde::Deserialize;
use shortas_common::shutdown::ShutdownSettings;

const DEV_RUN_MODE: &str = "development";

/// Must be set on AWS.
const REQUIRED_ON_AWS: &[&str] = &[
    "database.host",
    "database.username",
    "database.password",
    "database.database",
    "jwt.issuer",
    "jwt.jwks_url",
    "jwt.allowed_clients",
    "jwt.userinfo_url",
    "click_router.base_url",
    "route_verifier.base_url",
    "domain_verifier.base_url",
    "domain_verifier.txt_secret",
    "click_aggregator.base_url",
    "elasticsearch.url",
    "minio.bucket",
    "rabbitmq.url",
    "shared_domains.names",
    "email.from_address",
    "email.dashboard_base_url",
];

/// Root settings structure. Every section is `#[serde(default)]` so a
/// binary that only needs a subset (e.g. `notification-worker` doesn't
/// care about `server`/`jwt`/`click_router`/`elasticsearch`) can ship a
/// config file containing only the sections it actually reads.
#[derive(Debug, Clone, Deserialize)]
pub struct Settings {
    #[serde(default)]
    pub server: ServerSettings,
    #[serde(default)]
    pub database: DatabaseSettings,
    #[serde(default)]
    pub jwt: JwtSettings,
    #[serde(default)]
    pub click_router: ClickRouterSettings,
    #[serde(default)]
    pub route_verifier: RouteVerifierSettings,
    #[serde(default)]
    pub domain_verifier: DomainVerifierSettings,
    #[serde(default)]
    pub click_aggregator: ClickAggregatorSettings,
    #[serde(default)]
    pub elasticsearch: ElasticsearchSettings,
    #[serde(default)]
    pub minio: MinioSettings,
    #[serde(default)]
    pub rabbitmq: RabbitMqSettings,
    #[serde(default)]
    pub shared_domains: SharedDomainsSettings,
    #[serde(default)]
    pub email: EmailSettings,
    #[serde(default)]
    pub mcp: McpSettings,
    #[serde(default)]
    pub billing: BillingSettings,
    #[serde(default)]
    pub terms: TermsSettings,
    #[serde(default)]
    pub shutdown: ShutdownSettings,
}

/// The Terms users have to accept.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct TermsSettings {
    /// The current version: the date from which it applies, `2027-01-15`, as
    /// on the landing site's Terms page. Empty asks nobody to accept anything.
    pub version: String,
}

impl TermsSettings {
    pub fn current_version(&self) -> Option<String> {
        let version = self.version.trim();
        (!version.is_empty()).then(|| version.to_string())
    }

    fn validate(&self) -> Result<(), ConfigError> {
        match self.current_version() {
            Some(v) if v.len() != 10 || chrono::NaiveDate::parse_from_str(&v, "%Y-%m-%d").is_err() => Err(ConfigError::Message(
                format!("terms.version must be a date like 2027-01-15, or empty (APP__TERMS__VERSION is {v:?})"),
            )),
            _ => Ok(()),
        }
    }
}

/// Paid plans. Billing is off unless `billing.polar` is configured; with it
/// off there is no checkout, portal or webhook, and only admins set plans.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct BillingSettings {
    #[serde(default)]
    pub polar: Option<PolarSettings>,
}

impl BillingSettings {
    pub fn enabled(&self) -> bool {
        self.polar.is_some()
    }

    /// Deployments configured through the environment pass unset values as
    /// empty strings: billing counts as configured only with an access token,
    /// and an empty product id links no plan.
    pub fn normalize(&mut self) {
        if self.polar.as_ref().is_some_and(|p| p.access_token.trim().is_empty()) {
            self.polar = None;
        }
        if let Some(polar) = &mut self.polar {
            polar.products.retain(|_, product| !product.trim().is_empty());
        }
    }
}

/// Polar (merchant of record) settings. Secrets come from the environment:
/// `APP__BILLING__POLAR__ACCESS_TOKEN`, `APP__BILLING__POLAR__WEBHOOK_SECRET`.
#[derive(Clone, Deserialize)]
pub struct PolarSettings {
    /// `https://api.polar.sh`, or `https://sandbox-api.polar.sh` for the sandbox.
    #[serde(default = "default_polar_api_url")]
    pub api_url: String,
    pub access_token: String,
    pub webhook_secret: String,
    /// Where Polar sends the user after paying; may contain `{CHECKOUT_ID}`.
    pub success_url: String,
    /// Plan key -> Polar product id. Only plans listed here can be bought.
    #[serde(default)]
    pub products: std::collections::BTreeMap<String, String>,
}

// Keep the secrets out of logs.
impl std::fmt::Debug for PolarSettings {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PolarSettings")
            .field("api_url", &self.api_url)
            .field("access_token", &"<redacted>")
            .field("webhook_secret", &"<redacted>")
            .field("success_url", &self.success_url)
            .field("products", &self.products)
            .finish()
    }
}

fn default_polar_api_url() -> String {
    "https://api.polar.sh".to_string()
}

/// Remote MCP server (`/mcp`) settings.
#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct McpSettings {
    /// Serve `/mcp` and the protected-resource metadata. Off unless enabled.
    pub enabled: bool,
    /// Public URL of the MCP endpoint, advertised as the protected resource
    /// (e.g. `https://api.example.com/mcp`). Required when enabled.
    pub resource_url: String,
    /// `Host` header values `/mcp` accepts (DNS-rebinding protection). Empty
    /// means just the host of `resource_url`.
    pub allowed_hosts: Vec<String>,
    /// Scopes advertised as `scopes_supported`; omitted when empty.
    pub scopes: Vec<String>,
}

impl Default for McpSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            resource_url: String::new(),
            allowed_hosts: Vec::new(),
            scopes: Vec::new(),
        }
    }
}

impl McpSettings {
    /// The hosts `/mcp` accepts: the configured list, or else the host of
    /// `resource_url`.
    pub fn effective_allowed_hosts(&self) -> Vec<String> {
        if !self.allowed_hosts.is_empty() {
            return self.allowed_hosts.clone();
        }
        url::Url::parse(&self.resource_url)
            .ok()
            .and_then(|u| u.host_str().map(|h| h.trim_start_matches('[').trim_end_matches(']').to_string()))
            .into_iter()
            .collect()
    }
}

/// Shared domains settings.
#[derive(Debug, Clone, Deserialize)]
pub struct SharedDomainsSettings {
    /// In an environment variable, separate them with commas.
    #[serde(deserialize_with = "list_or_commas")]
    pub names: Vec<String>,
}

impl Default for SharedDomainsSettings {
    fn default() -> Self {
        Self {
            names: vec!["shortas.space".to_string()],
        }
    }
}

/// A list, or one string of comma-separated items as environment variables
/// give it.
fn list_or_commas<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Vec<String>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Items {
        List(Vec<String>),
        Commas(String),
    }
    Ok(match Items::deserialize(d)? {
        Items::List(items) => items,
        Items::Commas(text) => {
            text.split(',').map(str::trim).filter(|item| !item.is_empty()).map(String::from).collect()
        }
    })
}

/// HTTP server settings.
#[derive(Debug, Clone, Deserialize)]
pub struct ServerSettings {
    pub host: String,
    pub port: u16,
}

impl Default for ServerSettings {
    fn default() -> Self {
        Self {
            host: "0.0.0.0".to_string(),
            port: 8080,
        }
    }
}

/// PostgreSQL database settings.
#[derive(Debug, Clone, Deserialize)]
pub struct DatabaseSettings {
    pub host: String,
    pub port: u16,
    pub username: String,
    pub password: String,
    pub database: String,
    pub max_connections: u32,
}

impl DatabaseSettings {
    /// Get the connection string.
    pub fn connection_string(&self) -> String {
        format!(
            "postgres://{}:{}@{}:{}/{}",
            self.username, self.password, self.host, self.port, self.database
        )
    }
}

impl Default for DatabaseSettings {
    fn default() -> Self {
        Self {
            host: "localhost".to_string(),
            port: 5432,
            username: "postgres".to_string(),
            password: "postgres".to_string(),
            database: "shortas".to_string(),
            max_connections: 10,
        }
    }
}

/// Who issues the tokens the API accepts. One per environment.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum IdentityProvider {
    /// Keycloak: tokens carry `aud`, `email` and `realm_access.roles`.
    #[default]
    Keycloak,
    /// Cognito: access tokens carry `client_id` and `cognito:groups`, but no
    /// `aud` and no email, which comes from `userinfo_url`.
    Cognito,
}

/// JWT authentication settings.
#[derive(Debug, Clone, Deserialize)]
pub struct JwtSettings {
    pub issuer: String,
    /// The required `aud`. Keycloak only: Cognito access tokens have none.
    #[serde(default)]
    pub audience: String,
    pub jwks_url: String,
    #[serde(default)]
    pub provider: IdentityProvider,
    /// Cognito: the app client ids whose access tokens are accepted, comma
    /// separated (`APP__JWT__ALLOWED_CLIENTS=dashboardid,adminid`).
    #[serde(default)]
    pub allowed_clients: String,
    /// Cognito: the user pool's `/oauth2/userInfo` endpoint.
    #[serde(default)]
    pub userinfo_url: String,
}

impl JwtSettings {
    /// The app client ids in `allowed_clients`.
    pub fn allowed_client_ids(&self) -> Vec<&str> {
        self.allowed_clients.split(',').map(str::trim).filter(|c| !c.is_empty()).collect()
    }

    /// Reject a Cognito setup that would refuse every token or lose emails.
    pub fn validate(&self) -> Result<(), ConfigError> {
        match self.provider {
            IdentityProvider::Keycloak if self.audience.trim().is_empty() => Err(ConfigError::Message(
                "jwt.audience is required with the keycloak provider (set APP__JWT__AUDIENCE)".into(),
            )),
            IdentityProvider::Cognito if self.allowed_client_ids().is_empty() => Err(ConfigError::Message(
                "jwt.allowed_clients is required with the cognito provider (set APP__JWT__ALLOWED_CLIENTS)".into(),
            )),
            IdentityProvider::Cognito if self.userinfo_url.trim().is_empty() => Err(ConfigError::Message(
                "jwt.userinfo_url is required with the cognito provider (set APP__JWT__USERINFO_URL)".into(),
            )),
            _ => Ok(()),
        }
    }
}

impl Default for JwtSettings {
    fn default() -> Self {
        Self {
            issuer: "https://auth.shortas.work/realms/shortas".to_string(),
            audience: "shortas-api".to_string(),
            jwks_url: "https://auth.shortas.work/realms/shortas/protocol/openid-connect/certs".to_string(),
            provider: IdentityProvider::Keycloak,
            allowed_clients: String::new(),
            userinfo_url: String::new(),
        }
    }
}

/// Click Router API settings.
#[derive(Debug, Clone, Deserialize)]
pub struct ClickRouterSettings {
    pub base_url: String,
    pub timeout_ms: u64,
}

impl Default for ClickRouterSettings {
    fn default() -> Self {
        Self {
            base_url: "http://localhost:8081".to_string(),
            timeout_ms: 5000,
        }
    }
}

/// Route Verifier API settings (registers routes for ongoing Safe Browsing checks).
#[derive(Debug, Clone, Deserialize)]
pub struct RouteVerifierSettings {
    pub base_url: String,
    pub timeout_ms: u64,
}

impl Default for RouteVerifierSettings {
    fn default() -> Self {
        Self {
            base_url: "http://localhost:5831".to_string(),
            timeout_ms: 5000,
        }
    }
}

/// Domain Verifier API settings (registers domains for ongoing DNS verification).
#[derive(Debug, Clone, Deserialize)]
pub struct DomainVerifierSettings {
    pub base_url: String,
    pub timeout_ms: u64,
    /// Key for the TXT challenge value of custom domains. Required, and must
    /// stay the same across deployments: changing it changes the value for
    /// every domain added afterwards.
    #[serde(default)]
    pub txt_secret: String,
}

impl Default for DomainVerifierSettings {
    fn default() -> Self {
        Self {
            base_url: "http://localhost:5830".to_string(),
            timeout_ms: 5000,
            txt_secret: String::new(),
        }
    }
}

/// Click Aggregator API settings.
#[derive(Debug, Clone, Deserialize)]
pub struct ClickAggregatorSettings {
    pub base_url: String,
    pub timeout_ms: u64,
}

impl Default for ClickAggregatorSettings {
    fn default() -> Self {
        Self {
            base_url: "http://localhost:8082".to_string(),
            timeout_ms: 10000,
        }
    }
}

/// Elasticsearch settings.
#[derive(Debug, Clone, Deserialize)]
pub struct ElasticsearchSettings {
    pub url: String,
    pub routes_index: String,
}

impl Default for ElasticsearchSettings {
    fn default() -> Self {
        Self {
            url: "http://localhost:9200".to_string(),
            routes_index: "routes".to_string(),
        }
    }
}

/// MinIO/S3 settings.
#[derive(Debug, Clone, Deserialize)]
pub struct MinioSettings {
    /// Custom S3 endpoint (MinIO/LocalStack). Leave unset for real AWS S3.
    pub endpoint: Option<String>,
    /// Public endpoint for presigned URLs (browser-accessible). Falls back to endpoint if not set.
    pub public_endpoint: Option<String>,
    pub region: String,
    /// Static credentials (MinIO/LocalStack). Leave unset to use the ECS task's IAM role.
    pub access_key: Option<String>,
    pub secret_key: Option<String>,
    pub bucket: String,
}

impl Default for MinioSettings {
    fn default() -> Self {
        Self {
            endpoint: None,
            public_endpoint: None,
            region: "us-east-1".to_string(),
            access_key: None,
            secret_key: None,
            bucket: "shortas".to_string(),
        }
    }
}

/// RabbitMQ settings.
#[derive(Debug, Clone, Deserialize)]
pub struct RabbitMqSettings {
    pub url: String,
    pub domain_verification_queue: String,
    pub route_status_queue: String,
    /// Fanout exchange domain-verifier publishes `DomainStateChangedMessage` to.
    /// The consumer's queue must be bound to this exchange or messages are dropped.
    #[serde(default = "default_domain_state_exchange")]
    pub domain_state_exchange: String,
    /// Fanout exchange route-verifier publishes `RouteStatusChangedMessage` to.
    /// The consumer's queue must be bound to this exchange or messages are dropped.
    #[serde(default = "default_route_status_exchange")]
    pub route_status_exchange: String,
    /// Where Cert Bot's reports wait for the API.
    #[serde(default = "default_certificate_state_queue")]
    pub certificate_state_queue: String,
    /// Fanout exchange Cert Bot publishes its reports to.
    #[serde(default = "default_certificate_state_exchange")]
    pub certificate_state_exchange: String,
    #[serde(default = "default_notifications_exchange")]
    pub notifications_exchange: String,
    #[serde(default = "default_notifications_queue")]
    pub notifications_queue: String,
    #[serde(default = "default_notifications_retry_queue")]
    pub notifications_retry_queue: String,
    #[serde(default = "default_notifications_dead_queue")]
    pub notifications_dead_queue: String,
    /// Retry delay, enforced by the retry queue's message TTL.
    #[serde(default = "default_notifications_retry_delay_ms")]
    pub notifications_retry_delay_ms: u32,
    /// Redeliveries (via `x-death` count) before a message is routed to the dead queue.
    #[serde(default = "default_notifications_max_retries")]
    pub notifications_max_retries: i64,
}

fn default_domain_state_exchange() -> String {
    "domain.state.changed".to_string()
}

fn default_route_status_exchange() -> String {
    "route.status.changed".to_string()
}

fn default_certificate_state_queue() -> String {
    "certificate-state".to_string()
}

fn default_certificate_state_exchange() -> String {
    "certificate.state.changed".to_string()
}

fn default_notifications_exchange() -> String {
    "notifications".to_string()
}

fn default_notifications_queue() -> String {
    "notifications".to_string()
}

fn default_notifications_retry_queue() -> String {
    "notifications.retry".to_string()
}

fn default_notifications_dead_queue() -> String {
    "notifications.dead".to_string()
}

fn default_notifications_retry_delay_ms() -> u32 {
    30_000
}

fn default_notifications_max_retries() -> i64 {
    5
}

/// Email sending settings. "smtp" talks to a mail provider when credentials
/// are set, or to a local relay (MailHog in dev) when they are empty; "ses"
/// uses AWS SES via the ECS task's IAM role.
#[derive(Clone, Deserialize)]
pub struct EmailSettings {
    #[serde(default = "default_email_provider")]
    pub provider: String,
    #[serde(default)]
    pub smtp_host: String,
    #[serde(default)]
    pub smtp_port: u16,
    #[serde(default)]
    pub smtp_username: String,
    #[serde(default)]
    pub smtp_password: String,
    #[serde(default)]
    pub ses_region: String,
    #[serde(default = "default_from_address")]
    pub from_address: String,
    #[serde(default = "default_dashboard_base_url")]
    pub dashboard_base_url: String,
}

impl std::fmt::Debug for EmailSettings {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EmailSettings")
            .field("provider", &self.provider)
            .field("smtp_host", &self.smtp_host)
            .field("smtp_port", &self.smtp_port)
            .field("smtp_username", &self.smtp_username)
            .field("smtp_password", &"<redacted>")
            .field("ses_region", &self.ses_region)
            .field("from_address", &self.from_address)
            .field("dashboard_base_url", &self.dashboard_base_url)
            .finish()
    }
}

fn default_email_provider() -> String {
    // Prod-safe default: real deployments use SES via the ECS task's IAM role.
    // Local dev overrides this to "smtp" (MailHog) in development.toml.
    "ses".to_string()
}

fn default_from_address() -> String {
    "no-reply@shortas.space".to_string()
}

fn default_dashboard_base_url() -> String {
    "http://localhost:3000".to_string()
}

impl Default for EmailSettings {
    fn default() -> Self {
        Self {
            provider: default_email_provider(),
            smtp_host: "localhost".to_string(),
            smtp_port: 1025,
            smtp_username: String::new(),
            smtp_password: String::new(),
            ses_region: "us-east-1".to_string(),
            from_address: default_from_address(),
            dashboard_base_url: default_dashboard_base_url(),
        }
    }
}

impl Default for RabbitMqSettings {
    fn default() -> Self {
        Self {
            url: "amqp://localhost:5672".to_string(),
            domain_verification_queue: "domain-verification".to_string(),
            route_status_queue: "route-status".to_string(),
            domain_state_exchange: default_domain_state_exchange(),
            route_status_exchange: default_route_status_exchange(),
            certificate_state_queue: default_certificate_state_queue(),
            certificate_state_exchange: default_certificate_state_exchange(),
            notifications_exchange: default_notifications_exchange(),
            notifications_queue: default_notifications_queue(),
            notifications_retry_queue: default_notifications_retry_queue(),
            notifications_dead_queue: default_notifications_dead_queue(),
            notifications_retry_delay_ms: default_notifications_retry_delay_ms(),
            notifications_max_retries: default_notifications_max_retries(),
        }
    }
}

impl Settings {
    /// Load settings from config files and environment variables.
    ///
    /// Config files are loaded in the following order (later sources override earlier ones):
    /// 1. `{config_path}/default.toml` - Base configuration
    /// 2. `{config_path}/{run_mode}.toml` - Environment-specific config (optional)
    /// 3. `{config_path}/local.toml` - Local overrides, not in git (optional)
    /// 4. Environment variables with `APP__` prefix (e.g., `APP__SERVER__PORT=8080`)
    pub fn new(run_mode: Option<&str>, config_path: Option<&str>) -> Result<Self, ConfigError> {
        let settings = Self::load_unvalidated(run_mode, config_path, REQUIRED_ON_AWS)?;
        settings.validate()?;
        Ok(settings)
    }

    /// Load settings without the API's checks, for a worker that reads only
    /// some sections and checks those itself. On AWS, `required_on_aws` must
    /// be set, such as `database.host`.
    pub fn load_unvalidated(
        run_mode: Option<&str>,
        config_path: Option<&str>,
        required_on_aws: &[&str],
    ) -> Result<Self, ConfigError> {
        let run_mode = run_mode.unwrap_or(DEV_RUN_MODE);
        let path = config_path.unwrap_or("./config");
        if shortas_common::aws::is_aws(run_mode) {
            return Self::from_config(shortas_common::aws::load(path, run_mode, "APP", required_on_aws)?);
        }

        let s = Config::builder()
            // Start off by merging in the "default" configuration file
            .add_source(File::with_name(&format!("{}/default", path)))
            // Add in the current environment file
            // Default to 'development' env
            // Note that this file is _optional_
            .add_source(File::with_name(&format!("{}/{}", path, run_mode)).required(false))
            // Add in a local configuration file
            // This file shouldn't be checked in to git
            .add_source(File::with_name(&format!("{}/local", path)).required(false))
            // Add in settings from the environment (with a prefix of APP)
            // Eg.. `APP__SERVER__PORT=8080 ./target/app` would set the `server.port` key
            .add_source(Environment::with_prefix("APP").separator("__"))
            .build()?;

        Self::from_config(s)
    }

    pub fn from_config(config: Config) -> Result<Self, ConfigError> {
        let mut settings: Self = config.try_deserialize()?;
        settings.billing.normalize();
        Ok(settings)
    }

    /// Reject settings the API cannot run with.
    pub fn validate(&self) -> Result<(), ConfigError> {
        self.validate_billing()?;
        self.jwt.validate()?;
        self.terms.validate()?;
        if self.mcp.enabled {
            let ok = url::Url::parse(&self.mcp.resource_url)
                .is_ok_and(|u| matches!(u.scheme(), "http" | "https") && u.host_str().is_some());
            if !ok {
                return Err(ConfigError::Message(
                    "mcp.resource_url must be the public http(s) URL of /mcp when mcp.enabled (set APP__MCP__RESOURCE_URL)".into(),
                ));
            }
        }
        if self.domain_verifier.txt_secret.trim().is_empty() {
            return Err(ConfigError::Message(
                "domain_verifier.txt_secret is required (set APP__DOMAIN_VERIFIER__TXT_SECRET)".into(),
            ));
        }
        Ok(())
    }

    /// Reject an incomplete `billing.polar` section.
    pub fn validate_billing(&self) -> Result<(), ConfigError> {
        if let Some(polar) = &self.billing.polar {
            let required = [
                ("access_token", &polar.access_token),
                ("webhook_secret", &polar.webhook_secret),
                ("success_url", &polar.success_url),
                ("api_url", &polar.api_url),
            ];
            for (name, value) in required {
                if value.trim().is_empty() {
                    return Err(ConfigError::Message(format!(
                        "billing.polar.{name} is required when billing.polar is configured"
                    )));
                }
            }
        }
        Ok(())
    }

    /// Load settings with default run mode and config path.
    /// Convenience method for backwards compatibility.
    pub fn load() -> anyhow::Result<Self> {
        Self::new(None, None).map_err(|e| anyhow::anyhow!("Failed to load settings: {}", e))
    }
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            server: ServerSettings::default(),
            database: DatabaseSettings::default(),
            jwt: JwtSettings::default(),
            click_router: ClickRouterSettings::default(),
            route_verifier: RouteVerifierSettings::default(),
            domain_verifier: DomainVerifierSettings::default(),
            click_aggregator: ClickAggregatorSettings::default(),
            elasticsearch: ElasticsearchSettings::default(),
            minio: MinioSettings::default(),
            rabbitmq: RabbitMqSettings::default(),
            shared_domains: SharedDomainsSettings::default(),
            email: EmailSettings::default(),
            mcp: McpSettings::default(),
            billing: BillingSettings::default(),
            terms: TermsSettings::default(),
            shutdown: ShutdownSettings::default(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keycloak_is_the_default_provider_and_its_config_is_unchanged() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/config");
        for mode in ["development", "production"] {
            let jwt = Settings::load_unvalidated(Some(mode), Some(path), &[]).expect("config loads").jwt;
            assert_eq!(jwt.provider, IdentityProvider::Keycloak, "{mode}");
            assert!(!jwt.audience.is_empty(), "{mode}");
            jwt.validate().unwrap();
        }
        assert_eq!(JwtSettings::default().provider, IdentityProvider::Keycloak);
    }

    #[test]
    fn cognito_needs_its_app_clients_and_userinfo() {
        let mut jwt = JwtSettings { provider: IdentityProvider::Cognito, audience: String::new(), ..Default::default() };
        assert!(jwt.validate().unwrap_err().to_string().contains("allowed_clients"));
        jwt.allowed_clients = " dash , admin,".into();
        assert_eq!(jwt.allowed_client_ids(), ["dash", "admin"]);
        assert!(jwt.validate().unwrap_err().to_string().contains("userinfo_url"));
        jwt.userinfo_url = "https://pool.auth.eu-west-1.amazoncognito.com/oauth2/userInfo".into();
        jwt.validate().unwrap();
    }

    #[test]
    fn keycloak_needs_an_audience() {
        let jwt = JwtSettings { audience: " ".into(), ..Default::default() };
        assert!(jwt.validate().unwrap_err().to_string().contains("audience"));
    }

    #[test]
    fn nobody_is_asked_to_accept_terms_by_default() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/config");
        for mode in ["development", "production"] {
            let settings = Settings::load_unvalidated(Some(mode), Some(path), &[]).expect("config loads");
            assert_eq!(settings.terms.current_version(), None, "{mode}");
        }
        // Deployments pass an unset value as an empty string.
        TermsSettings { version: " ".into() }.validate().unwrap();
    }

    #[test]
    fn a_terms_version_is_a_date() {
        let terms = TermsSettings { version: " 2027-01-15 ".into() };
        terms.validate().unwrap();
        assert_eq!(terms.current_version().as_deref(), Some("2027-01-15"));
        for wrong in ["draft", "2027-13-01", "2027-1-15", "15.01.2027"] {
            assert!(TermsSettings { version: wrong.into() }.validate().is_err(), "{wrong} was accepted");
        }
    }

    #[test]
    fn mcp_is_off_by_default() {
        assert!(!Settings::default().mcp.enabled);
    }

    #[test]
    fn enabled_mcp_needs_a_resource_url() {
        let mut settings = Settings::default();
        settings.domain_verifier.txt_secret = "x".into();
        settings.validate().unwrap();
        settings.mcp.enabled = true;
        assert!(settings.validate().unwrap_err().to_string().contains("resource_url"));
        settings.mcp.resource_url = "https://api.example.com/mcp".into();
        settings.validate().unwrap();
    }

    #[test]
    fn mcp_allowed_hosts_default_to_the_resource_host() {
        let mut mcp = McpSettings { resource_url: "https://api.example.com/mcp".into(), ..Default::default() };
        assert_eq!(mcp.effective_allowed_hosts(), vec!["api.example.com".to_string()]);
        mcp.resource_url = "http://localhost:8090/mcp".into();
        assert_eq!(mcp.effective_allowed_hosts(), vec!["localhost".to_string()]);
        mcp.allowed_hosts = vec!["a.example".into(), "b.example:8443".into()];
        assert_eq!(mcp.effective_allowed_hosts(), vec!["a.example".to_string(), "b.example:8443".to_string()]);
    }

    #[test]
    fn validate_rejects_empty_txt_secret() {
        let settings = Settings::default();
        let err = settings.validate().unwrap_err();
        assert!(err.to_string().contains("txt_secret"));
    }

    #[test]
    fn validate_rejects_blank_txt_secret() {
        let mut settings = Settings::default();
        settings.domain_verifier.txt_secret = "   ".into();
        assert!(settings.validate().is_err());
    }

    #[test]
    fn validate_accepts_txt_secret() {
        let mut settings = Settings::default();
        settings.domain_verifier.txt_secret = "secret".into();
        assert!(settings.validate().is_ok());
    }

    #[test]
    fn billing_is_off_without_polar() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/config");
        let settings = Settings::new(Some("development"), Some(path)).expect("development config loads");
        assert!(settings.billing.polar.is_none());
        assert!(!settings.billing.enabled());
    }

    #[test]
    fn billing_parses_a_full_polar_section() {
        let toml = r#"
            [billing.polar]
            api_url = "https://sandbox-api.polar.sh"
            access_token = "polar_oat_test"
            webhook_secret = "whsec"
            success_url = "https://app.example.com/settings?checkout={CHECKOUT_ID}"
            [billing.polar.products]
            pro = "11111111-1111-1111-1111-111111111111"
        "#;
        let settings: Settings = Config::builder()
            .add_source(File::from_str(toml, config::FileFormat::Toml))
            .build()
            .unwrap()
            .try_deserialize()
            .unwrap();
        let polar = settings.billing.polar.as_ref().unwrap();
        assert!(settings.billing.enabled());
        assert_eq!(polar.api_url, "https://sandbox-api.polar.sh");
        assert_eq!(polar.products.get("pro").unwrap(), "11111111-1111-1111-1111-111111111111");
        assert!(!format!("{polar:?}").contains("polar_oat_test"));
    }

    #[test]
    fn billing_from_empty_env_values_is_off() {
        let empty = |token: &str| {
            let toml = format!(
                "[billing.polar]\naccess_token = \"{token}\"\nwebhook_secret = \"\"\nsuccess_url = \"\"\n[billing.polar.products]\npro = \"\"\n"
            );
            let mut settings: Settings = Config::builder()
                .add_source(File::from_str(&toml, config::FileFormat::Toml))
                .build()
                .unwrap()
                .try_deserialize()
                .unwrap();
            settings.billing.normalize();
            settings
        };
        assert!(!empty("").billing.enabled(), "no token: billing off, nothing to validate");
        assert!(empty("").validate_billing().is_ok());
        let partial = empty("polar_oat_x");
        assert!(partial.billing.enabled());
        assert!(partial.validate_billing().is_err(), "a token without the rest is an error");
        assert!(partial.billing.polar.unwrap().products.is_empty(), "an empty product id links nothing");
    }

    #[test]
    fn billing_rejects_blank_secrets() {
        let mut settings = Settings::default();
        settings.domain_verifier.txt_secret = "x".into();
        settings.billing.polar = Some(PolarSettings {
            api_url: default_polar_api_url(),
            access_token: "t".into(),
            webhook_secret: " ".into(),
            success_url: "https://app.example.com/settings".into(),
            products: Default::default(),
        });
        assert!(settings.validate().unwrap_err().to_string().contains("webhook_secret"));
    }

    #[test]
    fn development_config_has_txt_secret() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/config");
        let settings = Settings::new(Some("development"), Some(path)).expect("development config loads");
        assert!(!settings.domain_verifier.txt_secret.is_empty());
    }

    #[test]
    fn the_aws_profile_needs_only_its_required_settings() {
        let config = concat!(env!("CARGO_MANIFEST_DIR"), "/config");
        let settings = shortas_common::aws::testing::check_profile(config, "APP", REQUIRED_ON_AWS, |c| {
            let settings = Settings::from_config(c)?;
            settings.validate()?;
            Ok(settings)
        });
        assert_eq!(settings.jwt.provider, IdentityProvider::Cognito);
        assert_eq!(settings.email.provider, "ses");
        assert_eq!(settings.shared_domains.names, ["value"]);
        assert!(settings.minio.endpoint.is_none() && settings.minio.access_key.is_none());
    }
}
