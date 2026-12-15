//! Tells which app's in-app browser made a click, from its user agent.
//!
//! Separate from uaparser on purpose: apps can be added here without editing
//! the vendored regexes or changing `user_agent_family`, which the browser
//! breakdowns use.

/// Markers of each app, checked in order: the first app with a marker
/// contained in the user agent wins. Messenger comes before Facebook because
/// Messenger's user agents also carry Facebook's markers.
const IN_APP_BROWSERS: &[(&str, &[&str])] = &[
    ("messenger", &["FBAN/MessengerForiOS", "FB_IAB/MESSENGER", "FB_IAB/Orca-Android"]),
    ("instagram", &["Instagram "]),
    ("facebook", &["FBAN/", "FBAV/", "FB_IAB/", "[FBIOS"]),
    ("tiktok", &["musical_ly", "BytedanceWebview", "trill_", "TikTok"]),
    ("linkedin", &["LinkedInApp"]),
    ("snapchat", &["Snapchat/"]),
    ("twitter", &["Twitter for iPhone", "Twitter for iPad", "TwitterAndroid"]),
    ("line", &[" Line/"]),
    ("pinterest", &["[Pinterest/", "Pinterest for Android"]),
    ("wechat", &["MicroMessenger/"]),
];

/// The slug of the app whose in-app browser sent `user_agent`, or "" when it
/// is an ordinary browser.
pub fn in_app_browser(user_agent: &str) -> &'static str {
    IN_APP_BROWSERS
        .iter()
        .find(|(_, markers)| markers.iter().any(|marker| user_agent.contains(marker)))
        .map_or("", |(app, _)| app)
}

#[cfg(test)]
mod tests {
    use super::in_app_browser;

    #[test]
    fn recognises_each_app() {
        let cases = [
            ("instagram", "Mozilla/5.0 (iPhone; CPU iPhone OS 17_1 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Mobile/15E148 Instagram 307.0.0.34.111 (iPhone15,2; iOS 17_1; en_US; en; scale=3.00; 1179x2556; 532277143)"),
            ("instagram", "Mozilla/5.0 (Linux; Android 13; SM-S911B Build/TP1A.220624.014; wv) AppleWebKit/537.36 (KHTML, like Gecko) Version/4.0 Chrome/119.0.6045.163 Mobile Safari/537.36 Instagram 309.1.0.41.113 Android (33/13; 480dpi; 1080x2340; samsung; SM-S911B; dm1q; qcom; en_GB; 541635890)"),
            ("facebook", "Mozilla/5.0 (iPhone; CPU iPhone OS 17_1 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Mobile/15E148 [FBAN/FBIOS;FBAV/441.0.0.23.105;FBBV/541312345;FBDV/iPhone15,2;FBMD/iPhone;FBSN/iOS;FBSV/17.1;FBSS/3;FBID/phone;FBLC/en_US;FBOP/5]"),
            ("facebook", "Mozilla/5.0 (Linux; Android 13; Pixel 7 Build/TQ3A.230901.001; wv) AppleWebKit/537.36 (KHTML, like Gecko) Version/4.0 Chrome/118.0.5993.111 Mobile Safari/537.36 [FB_IAB/FB4A;FBAV/439.0.0.44.117;]"),
            ("messenger", "Mozilla/5.0 (iPhone; CPU iPhone OS 16_6 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Mobile/15E148 [FBAN/MessengerForiOS;FBAV/430.0.0.37.106;FBBV/521234567;FBDV/iPhone14,5;FBMD/iPhone;FBSN/iOS;FBSV/16.6;FBSS/3;FBCR/;FBID/phone;FBLC/en_US;FBOP/5]"),
            ("messenger", "Mozilla/5.0 (Linux; Android 12; SM-A525F Build/SP1A.210812.016; wv) AppleWebKit/537.36 (KHTML, like Gecko) Version/4.0 Chrome/117.0.5938.153 Mobile Safari/537.36 [FB_IAB/Orca-Android;FBAV/428.0.0.20.104;]"),
            ("tiktok", "Mozilla/5.0 (iPhone; CPU iPhone OS 17_0 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Mobile/15E148 musical_ly_32.1.0 JsSdk/2.0 NetType/WIFI Channel/App Store ByteLocale/en Region/US"),
            ("tiktok", "Mozilla/5.0 (Linux; Android 13; SM-G991B Build/TP1A.220624.014; wv) AppleWebKit/537.36 (KHTML, like Gecko) Version/4.0 Chrome/116.0.0.0 Mobile Safari/537.36 trill_310505 JsSdk/1.0 NetType/WIFI Channel/googleplay AppName/trill app_version/31.5.5 ByteLocale/en BytedanceWebview/d8a21c6"),
            ("linkedin", "Mozilla/5.0 (iPhone; CPU iPhone OS 17_1 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Mobile/15E148 [LinkedInApp]/9.29.6750"),
            ("snapchat", "Mozilla/5.0 (iPhone; CPU iPhone OS 17_1 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Mobile/15E148 Snapchat/12.60.0.37 (like Safari/8616.2.9.10.9, panda)"),
            ("twitter", "Mozilla/5.0 (iPhone; CPU iPhone OS 16_5 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Mobile/15E148 Twitter for iPhone/9.61"),
            ("twitter", "Mozilla/5.0 (Linux; Android 13; Pixel 6) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/117.0.0.0 Mobile Safari/537.36 TwitterAndroid"),
            ("line", "Mozilla/5.0 (iPhone; CPU iPhone OS 17_1 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Mobile/15E148 Safari Line/13.19.0"),
            ("pinterest", "Mozilla/5.0 (iPhone; CPU iPhone OS 17_1 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Mobile/15E148 [Pinterest/iOS]"),
            ("pinterest", "Mozilla/5.0 (Linux; Android 13; Pixel 7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/118.0.0.0 Mobile Safari/537.36 Pinterest for Android/11.40.1"),
            ("wechat", "Mozilla/5.0 (iPhone; CPU iPhone OS 17_1 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Mobile/15E148 MicroMessenger/8.0.43(0x18002b2c) NetType/WIFI Language/zh_CN"),
        ];
        for (app, user_agent) in cases {
            assert_eq!(in_app_browser(user_agent), app, "{user_agent}");
        }
    }

    #[test]
    fn ordinary_browsers_are_not_apps() {
        let browsers = [
            "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36",
            "Mozilla/5.0 (iPhone; CPU iPhone OS 17_1 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/17.1 Mobile/15E148 Safari/604.1",
            "Mozilla/5.0 (Macintosh; Intel Mac OS X 14.1; rv:121.0) Gecko/20100101 Firefox/121.0",
            "Pinterest/0.2 (+https://www.pinterest.com/bot.html)",
            "",
        ];
        for user_agent in browsers {
            assert_eq!(in_app_browser(user_agent), "", "{user_agent}");
        }
    }
}
