use std::str::FromStr;

use anyhow::Result;
use http::{StatusCode, Uri};
use string_format::*;

use crate::{
    core::{
        flow_module::{FlowModule, FlowStepContinuation},
        flow_router::{FlowRouter, FlowRouterContext, FlowRouterResult, RedirectType, Request},
    },
    settings::Redirect,
};

static IS_ROOT: &str = "is_root";
const INTERNAL_SWITCH: &str = "_internal";

#[derive(Debug, Clone)]
pub struct RootModule {
    redirect: Redirect,
}

impl RootModule {
    pub fn new(redirect: Redirect) -> Self {
        Self { redirect }
    }

    /// The start page's address. The domain comes from the visitor's `Host`
    /// header, so it can hold characters an address may not.
    fn index_uri(&self, domain: &str) -> Result<Uri> {
        let encoded_domain = urlencoding::encode(domain).into_owned();
        Ok(Uri::from_str(&string_format!(
            self.redirect.index_url.clone(),
            encoded_domain
        ))?)
    }
}

#[async_trait::async_trait()]
impl FlowModule for RootModule {
    async fn handle_start(
        &self,
        context: &mut FlowRouterContext,
        flow_router: &FlowRouter,
    ) -> Result<FlowStepContinuation> {
        if context.request.uri().path() == "/" {
            let domain = context.in_route.host.as_str();
            let index_path = format!("{}%2Findex", domain);

            // Check for custom index route: switch="internal", link="{domain}%2F.well-known%2Findex"
            if let Ok(Some(route)) = flow_router.get_route_by_switch(INTERNAL_SWITCH, &index_path).await {
                if let Some(ref dest) = route.dest {
                    context.result = Some(FlowRouterResult::Redirect(
                        dest.clone(),
                        RedirectType::Temporary,
                    ));
                    context.add_bool(IS_ROOT, true);
                    return Ok(FlowStepContinuation::Break);
                }
            }

            // Fall back to global index URL. Use the already-resolved `domain`
            // (from context.in_route.host, same as the custom-route lookup
            // above) rather than context.request.uri().host(): for a normal
            // HTTP/1.1 request the Host comes via the Host header, not the
            // request-line URI, so uri().host() is None here for virtually
            // all real traffic - unwrap()'ing it panicked the whole worker
            // thread on every request to "/" with no custom index route set.
            context.result = Some(FlowRouterResult::Proxied(
                self.index_uri(domain)?,
                StatusCode::OK,
            ));

            context.add_bool(IS_ROOT, true);

            return Ok(FlowStepContinuation::Break);
        }

        Ok(FlowStepContinuation::Continue)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_create_root_module() {
        let redirect = Redirect {
            index_url: "https://example.com".to_string(),
            not_found_url: "https://example.com/404".to_string(),
            blocked_url: "https://example.com/blocked".to_string(),
            qr_images_base_url: None,
            click_ids_enabled: false,
        };
        let module = RootModule::new(redirect.clone());

        assert_eq!(module.redirect.index_url, "https://example.com");
    }

    #[test]
    fn should_build_the_index_address_for_any_domain() {
        let module = RootModule::new(Redirect {
            index_url: "http://pages:5801/index?domain={}".to_string(),
            not_found_url: String::new(),
            blocked_url: String::new(),
            qr_images_base_url: None,
            click_ids_enabled: false,
        });

        for (domain, expected) in [
            ("go.example.com", "go.example.com"),
            ("", ""),
            ("a b", "a%20b"),
            ("a\"b", "a%22b"),
            ("<script>", "%3Cscript%3E"),
            ("a&domain=b", "a%26domain%3Db"),
            ("a/../../x#y", "a%2F..%2F..%2Fx%23y"),
            ("{}", "%7B%7D"),
            ("é.example", "%C3%A9.example"),
        ] {
            let uri = module.index_uri(domain).unwrap();
            assert_eq!(uri.host(), Some("pages"));
            assert_eq!(uri.path(), "/index");
            assert_eq!(uri.query(), Some(format!("domain={expected}").as_str()));
        }
    }

    #[test]
    fn should_clone_root_module() {
        let redirect = Redirect {
            index_url: "https://example.com".to_string(),
            not_found_url: "https://example.com/404".to_string(),
            blocked_url: "https://example.com/blocked".to_string(),
            qr_images_base_url: None,
            click_ids_enabled: false,
        };
        let module = RootModule::new(redirect);
        let cloned = module.clone();

        assert_eq!(cloned.redirect.index_url, "https://example.com");
    }
}
