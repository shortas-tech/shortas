//! Open Graph Module
//!
//! Serves a route's own link preview to link-preview crawlers (see
//! `core::bot`) instead of redirecting them, when the route has OpenGraph on.
//! Everyone else is redirected as usual. Preview fetches are not clicks, so
//! they are never registered.
//!
//! Runs after `Blocked` and `NotFound`, so a route that would not redirect a
//! person never gets a preview page either.

use anyhow::Result;
use http::StatusCode;

use crate::{
    core::{
        bot::is_preview_crawler,
        flow_module::{FlowModule, FlowStepContinuation},
        flow_router::{FlowRouter, FlowRouterContext, FlowRouterResult, FlowStep},
    },
    model::route::{RouteProperties, RouteStatus},
};

const IS_OPEN_GRAPH: &str = "is_open_graph";

#[derive(Clone, Default)]
pub struct OpenGraphModule {}

impl OpenGraphModule {
    pub fn new() -> Self {
        Self {}
    }

    /// The route has a preview to show, and the request is from a crawler.
    fn serves_preview(context: &FlowRouterContext) -> bool {
        let Some(route) = context.main_route.as_ref() else {
            return false;
        };
        matches!(route.status, RouteStatus::Active)
            && route.properties.opengraph
            && route.properties.og_title.as_deref().is_some_and(|t| !t.trim().is_empty())
            && context.user_agent.as_deref().is_some_and(is_preview_crawler)
    }
}

#[async_trait::async_trait()]
impl FlowModule for OpenGraphModule {
    async fn handle_start(
        &self,
        context: &mut FlowRouterContext,
        _flow_router: &FlowRouter,
    ) -> Result<FlowStepContinuation> {
        if Self::serves_preview(context) {
            context.add_bool(IS_OPEN_GRAPH, true);
        }
        Ok(FlowStepContinuation::Continue)
    }

    async fn handle_register(
        &self,
        context: &mut FlowRouterContext,
        _flow_router: &FlowRouter,
    ) -> Result<FlowStepContinuation> {
        if context.is_data_true(IS_OPEN_GRAPH) {
            // A preview fetch is not a click.
            context.current_step = FlowStep::BuildResult;
            return Ok(FlowStepContinuation::Break);
        }
        Ok(FlowStepContinuation::Continue)
    }

    async fn handle_build_result(
        &self,
        context: &mut FlowRouterContext,
        _flow_router: &FlowRouter,
    ) -> Result<FlowStepContinuation> {
        if !context.is_data_true(IS_OPEN_GRAPH) {
            return Ok(FlowStepContinuation::Continue);
        }
        let Some(route) = context.main_route.as_ref() else {
            return Ok(FlowStepContinuation::Continue);
        };
        let short_link = format!("https://{}/{}", context.in_route.host, context.in_route.path);
        let page = preview_page(&route.properties, &short_link, route.dest.as_deref());
        context.result = Some(FlowRouterResult::Html(page, StatusCode::OK));
        Ok(FlowStepContinuation::Break)
    }
}

/// Text for an HTML attribute or element: nothing in it can become markup.
pub fn escape_html(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for c in value.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(c),
        }
    }
    out
}

fn non_blank(value: &Option<String>) -> Option<&str> {
    value.as_deref().map(str::trim).filter(|v| !v.is_empty())
}

/// The preview page: Open Graph and Twitter card tags, and a plain link to the
/// destination for any client that shows it. Tags for blank fields are left out.
pub fn preview_page(props: &RouteProperties, short_link: &str, dest: Option<&str>) -> String {
    let title = escape_html(non_blank(&props.og_title).unwrap_or_default());
    let url = escape_html(short_link);
    let mut head = vec![
        r#"<meta charset="utf-8">"#.to_string(),
        format!("<title>{title}</title>"),
        r#"<meta property="og:type" content="website">"#.to_string(),
        format!(r#"<meta property="og:url" content="{url}">"#),
        format!(r#"<meta property="og:title" content="{title}">"#),
        format!(r#"<meta name="twitter:title" content="{title}">"#),
    ];
    if let Some(description) = non_blank(&props.og_description).map(escape_html) {
        head.push(format!(r#"<meta name="description" content="{description}">"#));
        head.push(format!(r#"<meta property="og:description" content="{description}">"#));
        head.push(format!(r#"<meta name="twitter:description" content="{description}">"#));
    }
    let card = match non_blank(&props.og_image_url).map(escape_html) {
        Some(image) => {
            head.push(format!(r#"<meta property="og:image" content="{image}">"#));
            head.push(format!(r#"<meta name="twitter:image" content="{image}">"#));
            "summary_large_image"
        }
        None => "summary",
    };
    head.push(format!(r#"<meta name="twitter:card" content="{card}">"#));

    // Only web addresses go in a link; an app link could be anything.
    let body = match dest.filter(|d| {
        let lower = d.trim_start().to_ascii_lowercase();
        lower.starts_with("https://") || lower.starts_with("http://")
    }) {
        Some(dest) => format!(r#"<a href="{}">{title}</a>"#, escape_html(dest)),
        None => format!("<p>{title}</p>"),
    };

    format!(
        "<!doctype html>\n<html>\n<head>\n{}\n</head>\n<body>{body}</body>\n</html>\n",
        head.join("\n")
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn props(title: &str, description: Option<&str>, image: Option<&str>) -> RouteProperties {
        RouteProperties {
            opengraph: true,
            og_title: Some(title.to_string()),
            og_description: description.map(str::to_string),
            og_image_url: image.map(str::to_string),
            ..Default::default()
        }
    }

    #[test]
    fn escape_html_escapes_markup_characters() {
        assert_eq!(escape_html(r#"<a href="x">'&'</a>"#), "&lt;a href=&quot;x&quot;&gt;&#39;&amp;&#39;&lt;/a&gt;");
        assert_eq!(escape_html("Spring sale – 20%"), "Spring sale – 20%");
    }

    #[test]
    fn page_carries_every_preview_tag() {
        let page = preview_page(
            &props("Spring sale", Some("Everything 20% off"), Some("https://cdn.example.com/card.png")),
            "https://sho.rt/sale",
            Some("https://shop.example.com/sale"),
        );
        for tag in [
            r#"<title>Spring sale</title>"#,
            r#"<meta property="og:title" content="Spring sale">"#,
            r#"<meta property="og:description" content="Everything 20% off">"#,
            r#"<meta property="og:image" content="https://cdn.example.com/card.png">"#,
            r#"<meta property="og:url" content="https://sho.rt/sale">"#,
            r#"<meta property="og:type" content="website">"#,
            r#"<meta name="twitter:card" content="summary_large_image">"#,
            r#"<meta name="twitter:title" content="Spring sale">"#,
            r#"<meta name="twitter:description" content="Everything 20% off">"#,
            r#"<meta name="twitter:image" content="https://cdn.example.com/card.png">"#,
            r#"<a href="https://shop.example.com/sale">Spring sale</a>"#,
        ] {
            assert!(page.contains(tag), "missing {tag} in\n{page}");
        }
        assert!(!page.to_ascii_lowercase().contains("<script"));
        assert!(!page.to_ascii_lowercase().contains("http-equiv"));
    }

    #[test]
    fn blank_optional_fields_leave_their_tags_out() {
        let page = preview_page(&props("Spring sale", Some("  "), None), "https://sho.rt/sale", None);
        assert!(!page.contains("og:image") && !page.contains("twitter:image"));
        assert!(!page.contains("og:description") && !page.contains("twitter:description"));
        assert!(page.contains(r#"<meta name="twitter:card" content="summary">"#));
        assert!(page.contains("<p>Spring sale</p>"));
    }

    #[test]
    fn markup_in_a_title_stays_text() {
        let page = preview_page(&props(r#""><script>alert(1)</script>"#, None, None), "https://sho.rt/x", None);
        assert!(page.contains(r#"<meta property="og:title" content="&quot;&gt;&lt;script&gt;alert(1)&lt;/script&gt;">"#));
        assert!(!page.contains("<script"));
    }

    #[test]
    fn only_web_destinations_are_linked() {
        for dest in ["javascript:alert(1)", "myapp://open", "data:text/html,hi"] {
            let page = preview_page(&props("Sale", None, None), "https://sho.rt/x", Some(dest));
            assert!(!page.contains("<a "), "{dest}");
        }
        let page = preview_page(&props("Sale", None, None), "https://sho.rt/x", Some(r#"https://e.com/?q="x"&a=1"#));
        assert!(page.contains(r#"<a href="https://e.com/?q=&quot;x&quot;&amp;a=1">"#));
    }
}
