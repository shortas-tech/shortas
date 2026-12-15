//! The referring site of a click: only the host of its Referer header.
//!
//! The rest of the referrer (path, query, fragment) is never kept, so it
//! cannot reach the click stream, the debug trace or the logs.

use http::{header::REFERER, HeaderMap};
use url::Url;

/// The lower-case host of the request's Referer, without a leading `www.`,
/// or "" when there is no Referer, it is not a URL, or it has no host.
pub fn referrer_host(headers: &HeaderMap) -> String {
    headers
        .get(REFERER)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| Url::parse(value.trim()).ok())
        .and_then(|url| url.host_str().map(str::to_ascii_lowercase))
        .map(|host| host.strip_prefix("www.").map(str::to_owned).unwrap_or(host))
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn host(referer: Option<&str>) -> String {
        let mut headers = HeaderMap::new();
        if let Some(referer) = referer {
            headers.insert(REFERER, referer.parse().unwrap());
        }
        referrer_host(&headers)
    }

    #[test]
    fn keeps_only_the_host() {
        assert_eq!(host(Some("https://www.News.example.com/story?id=7#top")), "news.example.com");
        assert_eq!(host(Some("http://blog.example.com:8080/a/b")), "blog.example.com");
        assert_eq!(host(Some("https://t.co/")), "t.co");
    }

    #[test]
    fn only_a_leading_www_is_removed() {
        assert_eq!(host(Some("https://www.example.com/")), "example.com");
        assert_eq!(host(Some("https://news.www.example.com/")), "news.www.example.com");
        assert_eq!(host(Some("https://wwwexample.com/")), "wwwexample.com");
    }

    #[test]
    fn app_referrers_keep_their_package() {
        assert_eq!(host(Some("android-app://com.google.android.gm/")), "com.google.android.gm");
    }

    #[test]
    fn no_usable_referrer_is_direct() {
        assert_eq!(host(None), "");
        assert_eq!(host(Some("")), "");
        assert_eq!(host(Some("not a url")), "");
        assert_eq!(host(Some("/relative/path")), "");
        assert_eq!(host(Some("about:blank")), "");
    }
}
