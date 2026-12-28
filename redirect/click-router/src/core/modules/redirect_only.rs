//! Redirect-Only Module
//!
//! This module handles requests that should be processed as simple redirects
//! without going through the full analytics and tracking pipeline.
//!
//! ## Functionality
//! - Detects when a request should be treated as redirect-only
//! - Skips tracking and analytics for redirect-only requests
//! - Optimizes performance by bypassing unnecessary processing steps
//!
//! ## Usage
//! The module is automatically invoked during the flow processing and determines
//! whether to skip to the BuildResult phase for simple redirects.

use anyhow::{Ok, Result};
use http::Method;

use crate::{
    core::{
        flow_module::{FlowModule, FlowStepContinuation},
        flow_router::{FlowRouter, FlowRouterContext, FlowStep, Request},
    },
    model::user_settings::SKIP_TRACKING,
};
const IS_REDIRECT_ONLY: &'static str = "is_redirect_only";

/// Module that handles redirect-only request processing
/// 
/// This module optimizes performance by identifying requests that only need
/// simple redirects and skipping unnecessary analytics processing.
#[derive(Clone)]
pub struct RedirectOnlyModule {}

impl RedirectOnlyModule {
    /// Creates a new RedirectOnlyModule instance
    /// 
    /// # Returns
    /// * A new RedirectOnlyModule ready for use in the flow pipeline
    pub fn new() -> Self {
        Self {}
    }

    async fn is_tracking_allowed(
        &self,
        flow_router: &FlowRouter,
        context: &mut FlowRouterContext<'_>,
    ) -> Result<bool> {
        if context
            .main_route
            .as_ref()
            .unwrap()
            .properties
            .owner_id
            .is_none()
        {
            return Ok(false);
        }

        let settings = flow_router
            .get_user_settings(
                context
                    .main_route
                    .as_ref()
                    .unwrap()
                    .properties
                    .owner_id
                    .as_ref()
                    .unwrap(),
            )
            .await;

        // The link still works, and an owner who skips tracking is never
        // tracked by mistake.
        let settings = match settings {
            std::result::Result::Ok(settings) => settings,
            Err(e) => {
                tracing::error!(error = %e, "User settings unavailable, click not recorded");
                return Ok(false);
            }
        };

        if let Some(settings) = settings {
            if settings.skip.iter().any(|s| s == SKIP_TRACKING) {
                return Ok(false);
            }

            if settings.overflow {
                return Ok(false);
            }
        }

        Ok(true)
    }

    async fn is_redirect_only(
        &self,
        flow_router: &FlowRouter,
        context: &mut FlowRouterContext<'_>,
    ) -> Result<bool> {
        //no need to register,
        //since it will be handle by not found module
        if context.main_route.is_none() {
            return Ok(true);
        }

        if context.request.method() == Method::HEAD {
            return Ok(true);
        }

        if !self.is_tracking_allowed(&flow_router, context).await? {
            return Ok(true);
        }

        Ok(false)
    }
}

#[async_trait::async_trait()]
impl FlowModule for RedirectOnlyModule {
    async fn handle_start(
        &self,
        context: &mut FlowRouterContext,
        flow_router: &FlowRouter,
    ) -> Result<FlowStepContinuation> {
        if self.is_redirect_only(&flow_router, context).await? {
            context.add_bool(IS_REDIRECT_ONLY, true);
        }

        return Ok(FlowStepContinuation::Continue);
    }

    async fn handle_register(
        &self,
        context: &mut FlowRouterContext,
        _flow_router: &FlowRouter,
    ) -> Result<FlowStepContinuation> {
        if context.is_data_true(IS_REDIRECT_ONLY) {
            // Set the step to BuildResult so the iterative flow will handle the build result step
            context.current_step = FlowStep::BuildResult;

            return Ok(FlowStepContinuation::Break);
        }

        Ok(FlowStepContinuation::Continue)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_create_redirect_only_module() {
        let _module = RedirectOnlyModule::new();
        // Module creation should work
        assert!(true);
    }

    #[test]
    fn should_clone_redirect_only_module() {
        let module = RedirectOnlyModule::new();
        let _cloned = module.clone();
        // Clone should work
        assert!(true);
    }
}
