//! User controller for user management and onboarding.

use salvo::prelude::*;

use crate::application::dto::{
    AcceptTermsDto, CompleteStepDto, InitWorkspaceDto, InitializationResponse, InitializationStatusResponse,
    OnboardingDto, UserProfileDto, UserSettingsDto,
};
use crate::domain::entities::{ApiError, UserOnboarding};
use crate::presentation::middleware::{render_error, render_success, DepotExt, UserExt};

use super::cors_preflight;

/// Build user controller router.
pub fn user_controller() -> Router {
    Router::with_path("user")
        .options(cors_preflight)
        .push(Router::with_path("me").get(get_current_user).options(cors_preflight))
        .push(Router::with_path("terms-acceptance").post(accept_terms).options(cors_preflight))
        .push(Router::with_path("initialize").post(initialize_user).options(cors_preflight))
        .push(Router::with_path("initialization-status").get(get_initialization_status).options(cors_preflight))
        .push(Router::with_path("onboarding/complete").post(complete_onboarding_step).options(cors_preflight))
}

/// Get current user profile.
#[endpoint(
    operation_id = "get_current_user",
    summary = "Get current user",
    description = "Get the current authenticated user's profile",
    tags("User"),
    responses(
        (status_code = 200, description = "User profile", body = UserProfileDto)
    )
)]
pub async fn get_current_user(depot: &mut Depot, res: &mut Response) {
    let user_profile = match depot.user_profile() {
        Ok(profile) => profile,
        Err(e) => {
            render_error(res, ApiError::unauthorized(e.to_string()));
            return;
        }
    };

    let mut dto = UserProfileDto::from_entity(user_profile.clone());
    if let Ok(state) = depot.app_state() {
        dto.is_blocked = state.blocked_users.is_blocked(&dto.id).await;
        dto.terms = state.terms.status(&dto.id).await.map(Into::into);
    }
    render_success(res, dto);
}

/// Accept the current Terms.
#[endpoint(
    operation_id = "accept_terms",
    summary = "Accept the Terms",
    description = "Record that the current user accepts the Terms. `version` must be the current one, from `GET user/me`; accepting it again changes nothing.",
    tags("User"),
    request_body = AcceptTermsDto,
    responses(
        (status_code = 204, description = "Accepted"),
        (status_code = 409, description = "This is not the current version", body = ApiError)
    )
)]
pub async fn accept_terms(req: &mut Request, depot: &mut Depot, res: &mut Response) {
    let (terms, user_id) = match (depot.app_state(), depot.user_id()) {
        (Ok(state), Ok(id)) => (state.terms.clone(), id),
        (Err(e), _) => return render_error(res, ApiError::internal(e.to_string())),
        (_, Err(e)) => return render_error(res, ApiError::unauthorized(e.to_string())),
    };
    let dto: AcceptTermsDto = match req.parse_json().await {
        Ok(dto) => dto,
        Err(e) => return render_error(res, ApiError::validation(e.to_string())),
    };
    match terms.accept(&user_id, &dto.version).await {
        Ok(()) => {
            res.status_code(StatusCode::NO_CONTENT);
        }
        Err(e) => render_error(res, e),
    }
}

/// Initialize user (create system workspace and user settings if needed).
#[endpoint(
    operation_id = "initialize_user",
    summary = "Initialize user",
    description = "Initialize default workspace and user settings for a new user",
    tags("User"),
    responses(
        (status_code = 200, description = "Initialization result with workspace and user settings", body = InitializationResponse)
    )
)]
pub async fn initialize_user(depot: &mut Depot, res: &mut Response) {
    let app_state = match depot.app_state() {
        Ok(state) => state,
        Err(e) => {
            render_error(res, ApiError::internal(e.to_string()));
            return;
        }
    };

    let user_id = match depot.user_id() {
        Ok(id) => id,
        Err(e) => {
            render_error(res, ApiError::unauthorized(e.to_string()));
            return;
        }
    };

    let user_email = depot.user_email().ok();

    // Check if the user already has their own System workspace - NOT just
    // any workspace, since being a member of a workspace shared with them
    // (e.g. just having accepted an invite) must not be mistaken for having
    // been initialized: they still need their own personal workspace.
    let existing_system_workspace = match app_state.workspace_repo.get_system_workspace(&user_id).await {
        Ok(ws) => ws,
        Err(e) => {
            render_error(res, e);
            return;
        }
    };

    let workspace = if let Some(ws) = existing_system_workspace {
        tracing::info!("User {} already has system workspace {}", user_id, ws.id);
        ws
    } else {
        // Create default workspace as System type
        match app_state.workspace_repo.create_system_workspace(&user_id).await {
            Ok(ws) => {
                tracing::info!("Created default workspace {} for user {}", ws.id, user_id);
                ws
            }
            Err(e) => {
                tracing::error!("Failed to create workspace for user {}: {:?}", user_id, e);
                render_error(res, e);
                return;
            }
        }
    };

    // Get user role in workspace
    let user_role = match app_state
        .workspace_repo
        .get_membership(workspace.id, &user_id)
        .await
    {
        Ok(Some(membership)) => Some(membership.role),
        _ => None,
    };

    // Create default user settings (not persisted yet since we don't have a user settings table)
    let user_settings = UserSettingsDto {
        email: user_email,
        ..Default::default()
    };

    render_success(
        res,
        InitializationResponse {
            workspace: Some(InitWorkspaceDto::from_entity(&workspace, user_role)),
            user_settings: Some(user_settings),
            message: "User initialization completed successfully".to_string(),
        },
    );
}

/// Check if user needs to go through initialization.
#[endpoint(
    operation_id = "get_initialization_status",
    summary = "Get initialization status",
    description = "Check if user needs to go through initialization",
    tags("User"),
    responses(
        (status_code = 200, description = "Initialization status indicating if user needs setup", body = InitializationStatusResponse)
    )
)]
pub async fn get_initialization_status(depot: &mut Depot, res: &mut Response) {
    let app_state = match depot.app_state() {
        Ok(state) => state,
        Err(e) => {
            render_error(res, ApiError::internal(e.to_string()));
            return;
        }
    };

    let user_id = match depot.user_id() {
        Ok(id) => id,
        Err(e) => {
            render_error(res, ApiError::unauthorized(e.to_string()));
            return;
        }
    };

    tracing::info!("Checking initialization status for user {}", user_id);

    // Check specifically for the user's own System workspace - not just any
    // workspace membership, since accepting an invite to someone else's
    // shared workspace must not look like "already initialized" and skip
    // creating their personal workspace.
    let has_workspaces = match app_state.workspace_repo.get_system_workspace(&user_id).await {
        Ok(ws) => ws.is_some(),
        Err(e) => {
            tracing::error!("Error checking system workspace for user {}: {:?}", user_id, e);
            false
        }
    };

    // Check if user has any domains
    let has_domains = match app_state.domain_repo.list_by_owner(&user_id).await {
        Ok(domains) => !domains.is_empty(),
        Err(e) => {
            tracing::error!("Error checking domains for user {}: {:?}", user_id, e);
            false
        }
    };

    // User settings not implemented yet, assume true for now
    let has_user_settings = true;

    // A custom domain is optional: users without one create links on the
    // shared domain(s) and can add their own later from the Domains page, so
    // having no domain must not keep sending them back to the setup wizard.
    // `has_domains` is still reported for the dashboard's information.
    let needs_initialization = !has_workspaces || !has_user_settings;

    tracing::info!(
        "User {} initialization status: needs_initialization={}, has_workspaces={}, has_domains={}, has_user_settings={}",
        user_id,
        needs_initialization,
        has_workspaces,
        has_domains,
        has_user_settings
    );

    render_success(
        res,
        InitializationStatusResponse {
            needs_initialization,
            has_workspaces,
            has_domains,
            has_user_settings,
        },
    );
}

/// Complete an onboarding step.
#[endpoint(
    operation_id = "complete_onboarding_step",
    summary = "Complete onboarding step",
    description = "Mark an onboarding step as completed",
    tags("User"),
    request_body(content = CompleteStepDto, description = "Step to complete"),
    responses(
        (status_code = 200, description = "Onboarding state", body = OnboardingDto)
    )
)]
pub async fn complete_onboarding_step(req: &mut Request, depot: &mut Depot, res: &mut Response) {
    let user_id = match depot.user_id() {
        Ok(id) => id,
        Err(e) => {
            render_error(res, ApiError::unauthorized(e.to_string()));
            return;
        }
    };

    let dto: CompleteStepDto = match req.parse_json().await {
        Ok(dto) => dto,
        Err(e) => {
            render_error(res, ApiError::validation(e.to_string()));
            return;
        }
    };

    // In a real implementation, this would persist the onboarding state
    let mut onboarding = UserOnboarding::new(user_id);
    onboarding.complete_step(&dto.step);

    render_success(res, OnboardingDto::from_entity(onboarding));
}
