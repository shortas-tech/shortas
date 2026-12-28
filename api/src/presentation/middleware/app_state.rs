//! Application state and middleware for dependency injection.

use async_trait::async_trait;
use salvo::prelude::*;
use sqlx::PgPool;
use std::sync::Arc;

use crate::application::links::Links;
use crate::application::services::{
    ApiKeyService,
    BlockedUsers,
    BillingService, ConversionService, ConversionStatsService, CoverageSignal, CoverageSync, EntitlementService,
    PlanEnforcementService, RouteService, Terms,
};
use crate::domain::traits::{
    AdminRepository, ApiKeyRepository, CertificateRepository, ClickCounter, ConversionRepository, DomainRepository, InvitationRepository, NotificationRepository,
    OutboxRepository, PlanRepository, RouteRepository, RouteSafetyRepository, SubscriptionRepository, TermsRepository, UserRepository, WorkspaceRepository,
};
use crate::infrastructure::{
    email::{build_email_sender, EmailSender},
    http_clients::{ClickAggregatorClient, ClickRouterClient, DomainVerifierClient, PolarClient, RouteVerifierClient},
    repositories::{
        PgAdminRepository, PgApiKeyRepository, PgCertificateRepository, PgConversionRepository, PgDomainRepository, PgInvitationRepository,
        PgNotificationRepository, PgOutboxRepository, PgPlanRepository, PgRouteRepository,
        PgRouteSafetyRepository, PgSubscriptionRepository, PgTermsRepository, PgUserRepository, PgWorkspaceRepository,
    },
    search::ElasticsearchService,
    storage::MinioService,
};
use crate::presentation::controllers::admin::{AdminServices, OverviewCache};
use crate::presentation::controllers::PlanServices;
use crate::settings::Settings;

/// Application state containing all services and repositories.
#[derive(Clone)]
pub struct AppState {
    /// Paid plans; `None` when billing is not configured.
    pub billing: Option<Arc<BillingService>>,
    pub subscription_repo: Arc<dyn SubscriptionRepository>,
    /// Cross-tenant reads and writes for system admins.
    pub admin_repo: Arc<dyn AdminRepository>,
    /// Applies the results of safety checks.
    pub route_safety_repo: Arc<dyn RouteSafetyRepository>,
    pub route_repo: Arc<dyn RouteRepository>,
    pub domain_repo: Arc<dyn DomainRepository>,
    pub workspace_repo: Arc<dyn WorkspaceRepository>,
    pub certificate_repo: Arc<dyn CertificateRepository>,
    pub outbox_repo: Arc<dyn OutboxRepository>,
    pub user_repo: Arc<dyn UserRepository>,
    /// Users a system admin blocked, cached for the auth middleware.
    pub blocked_users: Arc<BlockedUsers>,
    /// Who accepted the current Terms, cached for the auth middleware.
    pub terms: Arc<Terms>,
    /// Keys for the public API.
    pub api_key_service: Arc<ApiKeyService>,
    /// The admin overview, cached for 30 seconds.
    pub admin_overview: Arc<OverviewCache>,
    pub invitation_repo: Arc<dyn InvitationRepository>,
    pub notification_repo: Arc<dyn NotificationRepository>,
    pub email_sender: Arc<dyn EmailSender>,
    pub route_service: Arc<RouteService>,
    pub conversion_repo: Arc<dyn ConversionRepository>,
    pub conversion_service: Arc<ConversionService>,
    pub conversion_stats_service: Arc<ConversionStatsService>,
    /// Sends conversion coverage to the router; `main` runs it.
    pub coverage_sync: Arc<CoverageSync>,
    /// Wakes `coverage_sync` after a write that may change coverage.
    pub coverage_signal: CoverageSignal,
    pub plan_repo: Arc<dyn PlanRepository>,
    pub entitlement_service: Arc<EntitlementService>,
    /// Sets and clears plan suspensions.
    pub plan_enforcement: Arc<PlanEnforcementService>,
    pub click_router: Arc<ClickRouterClient>,
    pub route_verifier: Arc<RouteVerifierClient>,
    pub domain_verifier: Arc<DomainVerifierClient>,
    pub click_aggregator: Arc<ClickAggregatorClient>,
    pub search_service: Arc<ElasticsearchService>,
    pub storage_service: Arc<MinioService>,
    pub settings: Settings,
}

/// The repositories `AppState` is built from.
pub struct Repositories {
    pub route: Arc<dyn RouteRepository>,
    pub domain: Arc<dyn DomainRepository>,
    pub workspace: Arc<dyn WorkspaceRepository>,
    pub certificate: Arc<dyn CertificateRepository>,
    pub outbox: Arc<dyn OutboxRepository>,
    pub user: Arc<dyn UserRepository>,
    pub invitation: Arc<dyn InvitationRepository>,
    pub notification: Arc<dyn NotificationRepository>,
    pub plan: Arc<dyn PlanRepository>,
    pub conversion: Arc<dyn ConversionRepository>,
    pub subscription: Arc<dyn SubscriptionRepository>,
    pub admin: Arc<dyn AdminRepository>,
    pub route_safety: Arc<dyn RouteSafetyRepository>,
    pub terms: Arc<dyn TermsRepository>,
    pub api_key: Arc<dyn ApiKeyRepository>,
}

impl Repositories {
    /// The PostgreSQL repositories.
    pub fn postgres(pool: &PgPool) -> Self {
        Self {
            route: Arc::new(PgRouteRepository::new(pool.clone())),
            domain: Arc::new(PgDomainRepository::new(pool.clone())),
            workspace: Arc::new(PgWorkspaceRepository::new(pool.clone())),
            certificate: Arc::new(PgCertificateRepository::new(pool.clone())),
            outbox: Arc::new(PgOutboxRepository::new(pool.clone())),
            user: Arc::new(PgUserRepository::new(pool.clone())),
            invitation: Arc::new(PgInvitationRepository::new(pool.clone())),
            notification: Arc::new(PgNotificationRepository::new(pool.clone())),
            plan: Arc::new(PgPlanRepository::new(pool.clone())),
            conversion: Arc::new(PgConversionRepository::new(pool.clone())),
            subscription: Arc::new(PgSubscriptionRepository::new(pool.clone())),
            admin: Arc::new(PgAdminRepository::new(pool.clone())),
            route_safety: Arc::new(PgRouteSafetyRepository::new(pool.clone())),
            terms: Arc::new(PgTermsRepository::new(pool.clone())),
            api_key: Arc::new(PgApiKeyRepository::new(pool.clone())),
        }
    }
}

impl AppState {
    /// Create a new application state with all dependencies.
    pub async fn new(settings: Settings, pool: PgPool) -> anyhow::Result<Self> {
        let email_sender = build_email_sender(&settings.email).await?;
        Self::assemble(settings, Repositories::postgres(&pool), email_sender, None).await
    }

    /// Wires the services over the given repositories. `clicks` replaces the
    /// click-aggregator as the source of click counts for plan limits.
    pub async fn assemble(
        settings: Settings,
        repos: Repositories,
        email_sender: Arc<dyn EmailSender>,
        clicks: Option<Arc<dyn ClickCounter>>,
    ) -> anyhow::Result<Self> {
        let Repositories {
            route: route_repo,
            domain: domain_repo,
            workspace: workspace_repo,
            certificate: certificate_repo,
            outbox: outbox_repo,
            user: user_repo,
            invitation: invitation_repo,
            notification: notification_repo,
            plan: plan_repo,
            conversion: conversion_repo,
            subscription: subscription_repo,
            admin: admin_repo,
            route_safety: route_safety_repo,
            terms: terms_repo,
            api_key: api_key_repo,
        } = repos;

        // Create HTTP clients
        let click_router = Arc::new(ClickRouterClient::new(&settings.click_router)?);
        let route_verifier = Arc::new(RouteVerifierClient::new(&settings.route_verifier)?);
        let domain_verifier = Arc::new(DomainVerifierClient::new(&settings.domain_verifier)?);
        let click_aggregator = Arc::new(ClickAggregatorClient::new(&settings.click_aggregator)?);
        let clicks: Arc<dyn ClickCounter> = clicks.unwrap_or_else(|| click_aggregator.clone());
        let entitlement_service =
            Arc::new(EntitlementService::new(plan_repo.clone(), workspace_repo.clone()).with_clicks(clicks));

        // Create infrastructure services
        let search_service = Arc::new(ElasticsearchService::new(&settings.elasticsearch)?);
        let storage_service = Arc::new(MinioService::new(&settings.minio).await?);

        // Create application services
        let route_service = Arc::new(RouteService::new(
            route_repo.clone(),
            domain_repo.clone(),
            outbox_repo.clone(),
            click_router.clone(),
            workspace_repo.clone(),
            entitlement_service.clone(),
        ));

        let coverage_signal = CoverageSignal::default();
        let conversion_service = Arc::new(ConversionService::new(
            conversion_repo.clone(),
            workspace_repo.clone(),
            domain_repo.clone(),
            click_router.clone(),
            coverage_signal.clone(),
            entitlement_service.clone(),
        ));
        let plan_enforcement = Arc::new(PlanEnforcementService::new(
            plan_repo.clone(),
            entitlement_service.clone(),
            coverage_signal.clone(),
        ));
        let conversion_stats_service = Arc::new(ConversionStatsService::new(
            conversion_service.clone(),
            click_aggregator.clone(),
            entitlement_service.clone(),
        ));
        let coverage_sync = Arc::new(CoverageSync::new(
            route_service.clone(),
            conversion_repo.clone(),
            coverage_signal.clone(),
        ));

        let billing = match &settings.billing.polar {
            Some(polar) => {
                let provider = Arc::new(PolarClient::new(polar)?);
                let service =
                    BillingService::new(provider, subscription_repo.clone(), plan_repo.clone(), polar.products.clone())
                        .await?
                        .with_webhook_secret(polar.webhook_secret.clone());
                Some(Arc::new(service))
            }
            None => None,
        };

        let blocked_users = Arc::new(BlockedUsers::new(user_repo.clone()));
        let terms = Arc::new(Terms::new(terms_repo, settings.terms.current_version()));
        let api_key_service = Arc::new(ApiKeyService::new(
            api_key_repo,
            workspace_repo.clone(),
            entitlement_service.clone(),
            blocked_users.clone(),
            terms.clone(),
            settings.email.dashboard_base_url.clone(),
        ));

        Ok(Self {
            billing,
            subscription_repo,
            admin_repo,
            route_safety_repo,
            route_repo,
            domain_repo,
            workspace_repo,
            certificate_repo,
            outbox_repo,
            blocked_users,
            terms,
            api_key_service,
            admin_overview: Arc::default(),
            user_repo,
            invitation_repo,
            notification_repo,
            email_sender,
            route_service,
            conversion_repo,
            conversion_service,
            conversion_stats_service,
            coverage_sync,
            coverage_signal,
            plan_repo,
            entitlement_service,
            plan_enforcement,
            click_router,
            route_verifier,
            domain_verifier,
            click_aggregator,
            search_service,
            storage_service,
            settings,
        })
    }
}

impl AppState {
    pub fn plan_services(&self) -> PlanServices {
        PlanServices {
            entitlements: self.entitlement_service.clone(),
            plans: self.plan_repo.clone(),
            enforcement: self.plan_enforcement.clone(),
            billing: self.billing.clone(),
        }
    }

    /// Links as AI assistants and the public API use them.
    pub fn links(&self) -> Links {
        Links {
            routes: self.route_service.clone(),
            route_repo: self.route_repo.clone(),
            domain_repo: self.domain_repo.clone(),
            entitlements: self.entitlement_service.clone(),
            clicks: self.click_aggregator.clone(),
        }
    }

    pub fn admin_services(&self) -> AdminServices {
        AdminServices {
            repo: self.admin_repo.clone(),
            blocked_users: self.blocked_users.clone(),
            overview: self.admin_overview.clone(),
            router: self.click_router.clone(),
            verifier: self.domain_verifier.clone(),
        }
    }
}

/// Middleware to inject AppState into depot.
#[derive(Clone)]
pub struct AppStateMiddleware {
    app_state: AppState,
}

impl AppStateMiddleware {
    pub fn new(app_state: AppState) -> Self {
        Self { app_state }
    }
}

#[async_trait]
impl Handler for AppStateMiddleware {
    async fn handle(
        &self,
        _req: &mut Request,
        depot: &mut Depot,
        _res: &mut Response,
        ctrl: &mut FlowCtrl,
    ) {
        depot.insert_typed(self.app_state.plan_services());
        depot.insert_typed(self.app_state.admin_services());
        depot.insert_typed(self.app_state.clone());
        ctrl.call_next(_req, depot, _res).await;
    }
}

/// Extension trait for getting AppState from depot.
pub trait DepotExt {
    fn app_state(&self) -> anyhow::Result<&AppState>;
}

impl DepotExt for Depot {
    fn app_state(&self) -> anyhow::Result<&AppState> {
        self.get_typed::<AppState>()
            .map_err(|_| anyhow::anyhow!("AppState not found in depot"))
    }
}
