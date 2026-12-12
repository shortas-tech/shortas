//! Link-preview crawlers: the fetchers chat and social apps send to build a
//! preview card for a shared link.
//!
//! This is deliberately a short, explicit list rather than uaparser's "Spider"
//! device brand: some preview fetchers (WhatsApp, Skype) don't look like bots
//! to uaparser, and search spiders, which don't build previews, do. A fetcher
//! missing from the list just gets the usual redirect, and so the
//! destination's own preview.

/// Tokens found anywhere in a preview fetcher's user agent, lower case.
const PREVIEW_CRAWLER_TOKENS: &[&str] = &[
    "facebookexternalhit", // Facebook, Messenger, Instagram; also sent by iMessage
    "facebot",
    "twitterbot", // X
    "slackbot-linkexpanding",
    "slack-imgproxy",
    "linkedinbot",
    "discordbot",
    "telegrambot",
    "skypeuripreview", // Skype, Teams
    "pinterestbot",
    "redditbot",
    "embedly",
    "vkshare",
    "iframely",
    "applebot",
    "mastodon",
    "google-pagerenderer", // Google Chat
];

/// Tokens a preview fetcher's user agent starts with, lower case. WhatsApp's
/// fetcher sends only `WhatsApp/<version>`; matching anywhere would also catch
/// browsers that mention it.
const PREVIEW_CRAWLER_PREFIXES: &[&str] = &["whatsapp/"];

/// Whether a request with this user agent comes from a link-preview crawler.
pub fn is_preview_crawler(user_agent: &str) -> bool {
    let ua = user_agent.trim_start().to_ascii_lowercase();
    PREVIEW_CRAWLER_PREFIXES.iter().any(|p| ua.starts_with(p))
        || PREVIEW_CRAWLER_TOKENS.iter().any(|t| ua.contains(t))
}

#[cfg(test)]
mod tests {
    use super::is_preview_crawler;

    #[test]
    fn known_preview_fetchers_are_crawlers() {
        let crawlers = [
            ("facebook", "facebookexternalhit/1.1 (+http://www.facebook.com/externalhit_uatext.php)"),
            ("facebot", "Facebot"),
            ("x", "Twitterbot/1.0"),
            ("slack", "Slackbot-LinkExpanding 1.0 (+https://api.slack.com/robots)"),
            ("slack images", "Slack-ImgProxy (+https://api.slack.com/robots)"),
            ("linkedin", "LinkedInBot/1.0 (compatible; Mozilla/5.0; Apache-HttpClient +http://www.linkedin.com)"),
            ("discord", "Mozilla/5.0 (compatible; Discordbot/2.0; +https://discordapp.com)"),
            ("telegram", "TelegramBot (like TwitterBot)"),
            ("whatsapp", "WhatsApp/2.23.20.0 A"),
            ("skype", "Mozilla/5.0 (Windows NT 6.1; WOW64) SkypeUriPreview Preview/0.5 skype-url-preview@microsoft.com"),
            ("pinterest", "Mozilla/5.0 (compatible; Pinterestbot/1.0; +http://www.pinterest.com/bot.html)"),
            ("reddit", "Mozilla/5.0 (compatible; redditbot/1.0; +http://www.reddit.com/feedback)"),
            ("embedly", "Mozilla/5.0 (compatible; Embedly/0.2; +http://support.embed.ly/)"),
            ("vk", "Mozilla/5.0 (compatible; vkShare; +http://vk.com/dev/Share)"),
            ("iframely", "Iframely/1.3.1 (+https://iframely.com/docs/about) Atlassian"),
            ("applebot", "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_5) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/13.1.1 Safari/605.1.15 (Applebot/0.1; +http://www.apple.com/go/applebot)"),
            ("mastodon", "http.rb/5.1.1 (Mastodon/4.2.0; +https://mastodon.social/)"),
            ("google chat", "Mozilla/5.0 (Windows NT 6.1; WOW64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/49.0.2623.75 Safari/537.36 Google (+https://developers.google.com/+/web/snippet/) Google-PageRenderer"),
            ("imessage", "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_11_1) AppleWebKit/601.2.4 (KHTML, like Gecko) Version/9.0.1 Safari/601.2.4 facebookexternalhit/1.1 Facebot Twitterbot/1.0"),
        ];
        for (name, ua) in crawlers {
            assert!(is_preview_crawler(ua), "{name}: {ua}");
        }
    }

    #[test]
    fn people_and_search_spiders_are_not_crawlers() {
        let others = [
            ("chrome", "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36"),
            ("ios safari", "Mozilla/5.0 (iPhone; CPU iPhone OS 17_5 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/17.5 Mobile/15E148 Safari/604.1"),
            ("googlebot", "Mozilla/5.0 (compatible; Googlebot/2.1; +http://www.google.com/bot.html)"),
            ("android browser mentioning whatsapp", "Mozilla/5.0 (Linux; Android 14) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0 Mobile Safari/537.36 WhatsApp/2.24"),
            ("empty", ""),
        ];
        for (name, ua) in others {
            assert!(!is_preview_crawler(ua), "{name}: {ua}");
        }
    }

    #[test]
    fn case_does_not_matter() {
        assert!(is_preview_crawler("TWITTERBOT/1.0"));
        assert!(is_preview_crawler("whatsapp/2.0"));
    }
}
