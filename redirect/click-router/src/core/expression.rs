use anyhow::Result;

use crate::{
    core::{
        flow_router::FlowRouterContext,
        location::Country,
        user_agent::{Device, UserAgent, OS},
        InitOnce,
    },
    model::{
        expression::{
            Country as CountryExpr, Date as DateExpr, DayOfMonth, DayOfWeek, DefaultOperator,
            Device as DeviceExpr, Expression, Lang as LangExpr, Month, OS as OSExpr, RND, UA as UAExpr,
        },
        route::ConditionalRouting,
    },
};
use chrono::{prelude::*, DateTime, Utc};
use rand::rng;
use rand::RngExt;

use super::language::Language;

/// The dashboard sends the first form, assistants the second.
const DATE_FORMATS: [&str; 2] = ["%Y-%m-%d", "%Y%m%d"];

/// Names a rule may use, with what the detector (or the country lookup)
/// reports for the same thing. In-app browsers ("WebView") are left out.
const BROWSER_NAMES: &[(&str, &[&str])] = &[
    ("Chrome", &["Chrome Mobile", "Chrome Mobile iOS"]),
    ("Firefox", &["Firefox Mobile", "Firefox iOS"]),
    ("Safari", &["Mobile Safari"]),
    ("Edge", &["Edge Mobile"]),
    ("Opera", &["Opera Mobile", "Opera Mini"]),
];
const OS_NAMES: &[(&str, &[&str])] = &[("macOS", &["Mac OS X"]), ("ChromeOS", &["Chrome OS"])];
const COUNTRY_NAMES: &[(&str, &[&str])] = &[("UK", &["GB"])];

/// Systems and browsers that tell phones, tablets and computers apart. Keep in
/// step with `ui/dashboard/src/utils/deviceType.ts`, so that a rule and the
/// link's statistics agree.
const MOBILE_OS: &[&str] = &["iOS", "Windows Phone", "KaiOS", "BlackBerry OS"];
const DESKTOP_OS: &[&str] = &["Windows", "Mac OS X", "Linux", "Ubuntu", "Fedora", "Chrome OS", "FreeBSD"];
const TABLET_BROWSERS: &[&str] = &["Chrome", "Chromium", "Firefox", "Edge", "Opera"];

fn one_of(value: &str, names: &[&str]) -> bool {
    names.iter().any(|name| value.eq_ignore_ascii_case(name))
}

/// Whether the detected `actual` is what a rule calls `wanted`.
fn is_named(actual: &str, wanted: &str, names: &[(&str, &[&str])]) -> bool {
    actual.eq_ignore_ascii_case(wanted)
        || names
            .iter()
            .any(|(name, detected)| wanted.eq_ignore_ascii_case(name) && one_of(actual, detected))
}

// `get` rather than an index: these compare text from visitors and customers,
// and an index inside a character would panic.
fn starts_with(value: &str, prefix: &str) -> bool {
    value.get(..prefix.len()).is_some_and(|start| start.eq_ignore_ascii_case(prefix))
}

fn ends_with(value: &str, suffix: &str) -> bool {
    value
        .len()
        .checked_sub(suffix.len())
        .and_then(|at| value.get(at..))
        .is_some_and(|end| end.eq_ignore_ascii_case(suffix))
}

fn parse_date(date: &str) -> Option<NaiveDate> {
    DATE_FORMATS.iter().find_map(|format| NaiveDate::parse_from_str(date, format).ok())
}

/// The kind of device a click came from, when it can be told.
fn device_kind(os: Option<&OS>, ua: Option<&UserAgent>, device: &Device) -> Option<&'static str> {
    let os = os.map_or("", |os| os.family.as_str());
    let browser = ua.map_or("", |ua| ua.family.as_str());

    if one_of(&device.family, &["Spider"]) {
        None
    } else if one_of(&device.family, &["iPad"]) || one_of(os, &["iPadOS"]) {
        Some("Tablet")
    } else if one_of(os, &["Android"]) {
        Some(if one_of(browser, TABLET_BROWSERS) { "Tablet" } else { "Mobile" })
    } else if one_of(os, MOBILE_OS) {
        Some("Mobile")
    } else if one_of(os, DESKTOP_OS) {
        Some("Desktop")
    } else {
        None
    }
}

#[derive(Clone)]
pub struct ExpressionEvaluator {}

impl ExpressionEvaluator {
    pub fn new() -> Self {
        Self {}
    }
    fn eval_country(
        &self,
        client_country: &InitOnce<Option<Country>>,
        country: &CountryExpr,
    ) -> bool {
        // Use as_ref() to avoid moving out of the reference
        if let Some(client_country) = client_country.as_ref().as_ref() {
            // Use direct comparison without allocating lowercase string
            let iso = &client_country.iso_code;

            let result = match country {
                CountryExpr::EQ(str) => is_named(iso, str, COUNTRY_NAMES),
                CountryExpr::Ends(str) => ends_with(iso, str),
                CountryExpr::Starts(str) => starts_with(iso, str),
                CountryExpr::IN(array) => array.iter().any(|i| is_named(iso, i, COUNTRY_NAMES)),
            };

            return result;
        }

        false
    }

    fn eval_lang(&self, client_langs: &InitOnce<Option<Vec<Language>>>, lang: &LangExpr) -> bool {
        if let Some(client_langs) = client_langs.as_ref().as_ref() {
            if let Some(top_lang) = client_langs.first() {
                // "en-GB" is "en". Visitors can send anything here.
                let top_lang = top_lang.name.get(..2).unwrap_or(&top_lang.name);

                let result = match lang {
                    LangExpr::EQ(str) => top_lang.eq_ignore_ascii_case(&str),
                    LangExpr::IN(array) => array.iter().any(|i| top_lang.eq_ignore_ascii_case(&i)),
                };

                return result;
            }
        }

        false
    }

    fn eval_ua(&self, client_ua: &InitOnce<Option<UserAgent>>, ua: &UAExpr) -> bool {
        // Use as_ref() to avoid moving out of the reference
        if let Some(client_ua) = client_ua.as_ref().as_ref() {
            // Use direct comparison without allocating lowercase string
            let family = &client_ua.family;

            let result = match ua {
                UAExpr::EQ(str) => is_named(family, str, BROWSER_NAMES),
                UAExpr::Ends(str) => ends_with(family, str),
                UAExpr::Starts(str) => starts_with(family, str),
                UAExpr::IN(array) => array.iter().any(|i| is_named(family, i, BROWSER_NAMES)),
            };

            return result;
        }

        false
    }

    fn eval_os(&self, client_os: &InitOnce<Option<OS>>, os: &OSExpr) -> bool {
        // Use as_ref() to avoid moving out of the reference
        if let Some(client_os) = client_os.as_ref().as_ref() {
            // Use direct comparison without allocating lowercase string
            let family = &client_os.family;

            let result = match os {
                OSExpr::EQ(str) => is_named(family, str, OS_NAMES),
                OSExpr::Ends(str) => ends_with(family, str),
                OSExpr::Starts(str) => starts_with(family, str),
                OSExpr::IN(array) => array.iter().any(|i| is_named(family, i, OS_NAMES)),
            };

            return result;
        }

        false
    }

    fn eval_device(
        &self,
        client_device: &InitOnce<Option<Device>>,
        client_os: &InitOnce<Option<OS>>,
        client_ua: &InitOnce<Option<UserAgent>>,
        device: &DeviceExpr,
    ) -> bool {
        // Use as_ref() to avoid moving out of the reference
        if let Some(client_device) = client_device.as_ref().as_ref() {
            // Use direct comparison without allocating lowercase string
            let family = &client_device.family;
            let kind = device_kind(client_os.as_ref().as_ref(), client_ua.as_ref().as_ref(), client_device);
            // A rule names a model ("iPhone") or a kind of device ("Mobile").
            let is = |wanted: &str| {
                let wanted = if one_of(wanted, &["Smartphone"]) { "Mobile" } else { wanted };
                family.eq_ignore_ascii_case(wanted) || kind.is_some_and(|kind| kind.eq_ignore_ascii_case(wanted))
            };

            let result = match device {
                DeviceExpr::EQ(str) => is(str),
                DeviceExpr::Ends(str) => ends_with(family, str),
                DeviceExpr::Starts(str) => starts_with(family, str),
                DeviceExpr::IN(array) => array.iter().any(|i| is(i)),
            };

            return result;
        }

        false
    }

    fn eval_rnd(&self, rnd: &RND) -> bool {
        // 0 to 99, so "less than 20" is exactly 20 percent.
        self.eval_draw(rng().random_range(0..100), rnd)
    }

    fn eval_draw(&self, rng: u32, rnd: &RND) -> bool {
        let result = match rnd {
            RND::EQ(num) => *num == rng,
            RND::GT(num) => rng > *num,
            RND::LT(num) => rng < *num,
            RND::IN(nums) => nums.iter().any(|&i| rng == i),
        };

        return result;
    }

    fn eval_day_of_month(&self, date_time: &DateTime<Utc>, day_of_month: &DayOfMonth) -> bool {
        let request_day_of_month = date_time.day();

        let result = match day_of_month {
            DayOfMonth::EQ(day) => *day == request_day_of_month,
            DayOfMonth::GT(day) => request_day_of_month > *day,
            DayOfMonth::LT(day) => request_day_of_month < *day,
            DayOfMonth::IN(days) => days.iter().any(|&i| request_day_of_month == i),
        };

        return result;
    }

    fn eval_day_of_week(&self, date_time: &DateTime<Utc>, day_of_week: &DayOfWeek) -> bool {
        let request_day_of_week = date_time.weekday().num_days_from_sunday();

        let result = match day_of_week {
            DayOfWeek::EQ(day) => *day == request_day_of_week,
            DayOfWeek::GT(day) => request_day_of_week > *day,
            DayOfWeek::LT(day) => request_day_of_week < *day,
            DayOfWeek::IN(days) => days.iter().any(|&i| request_day_of_week == i),
        };

        return result;
    }

    fn eval_month(&self, date_time: &DateTime<Utc>, month: &Month) -> bool {
        let request_month = date_time.month();

        match month {
            Month::EQ(month) => request_month == *month,
            Month::GT(month) => request_month > *month,
            Month::LT(month) => request_month < *month,
            Month::IN(months) => months.contains(&request_month),
        }
    }

    fn eval_date(&self, date_time: &DateTime<Utc>, date: &DateExpr) -> bool {
        let today = date_time.date_naive();
        let is = |date: &str, matches: fn(&NaiveDate, &NaiveDate) -> bool| {
            parse_date(date).is_some_and(|date| matches(&today, &date))
        };

        match date {
            DateExpr::EQ(date) => is(date, NaiveDate::eq),
            DateExpr::GT(date) => is(date, NaiveDate::gt),
            DateExpr::LT(date) => is(date, NaiveDate::lt),
            DateExpr::IN(dates) => dates.iter().any(|date| is(date, NaiveDate::eq)),
        }
    }

    fn eval_expression(&self, router_context: &FlowRouterContext, expr: &Expression) -> bool {
        // Accumulate inline instead of collecting into a Vec<bool> - this
        // runs once per ConditionalRouting entry, so a heap allocation here
        // is pure overhead on every request that evaluates a conditional
        // route.
        let mut any = false;
        let mut all = true;
        // Without rules a condition must match nobody, not everybody.
        let mut empty = true;

        macro_rules! eval {
            ($value:expr) => {{
                let result = $value;
                empty = false;
                any = any || result;
                all = all && result;
            }};
        }

        if let Some(country) = &expr.country {
            eval!(self.eval_country(&router_context.client_country, country));
        };

        if let Some(lang) = &expr.lang {
            eval!(self.eval_lang(&router_context.client_langs, lang));
        };

        if let Some(ua) = &expr.ua {
            eval!(self.eval_ua(&router_context.client_ua, ua));
        };

        if let Some(os) = &expr.os {
            eval!(self.eval_os(&router_context.client_os, os));
        };

        if let Some(dev) = &expr.device {
            eval!(self.eval_device(
                &router_context.client_device,
                &router_context.client_os,
                &router_context.client_ua,
                dev,
            ));
        };

        if let Some(rnd) = &expr.rnd {
            eval!(self.eval_rnd(rnd));
        };

        if let Some(day) = &expr.day_of_month {
            eval!(self.eval_day_of_month(&router_context.utc, day));
        };

        if let Some(day) = &expr.day_of_week {
            eval!(self.eval_day_of_week(&router_context.utc, day));
        };

        if let Some(date) = &expr.date {
            eval!(self.eval_date(&router_context.utc, date));
        };

        if let Some(month) = &expr.month {
            eval!(self.eval_month(&router_context.utc, month));
        };

        match &expr.default_operator {
            Some(DefaultOperator::Or) => any,
            // The dashboard stores no operator and says "all must match".
            Some(DefaultOperator::And) | None => all && !empty,
        }
    }
}

impl ExpressionEvaluator {
    fn eval(&self, router_context: &FlowRouterContext, expr: &Expression) -> Result<bool> {
        Ok(self.eval_expression(router_context, expr))
    }

    pub fn find<'a>(
        &self,
        router_context: &FlowRouterContext,
        conditions: &'a Vec<ConditionalRouting>,
    ) -> Option<&'a ConditionalRouting> {
        let result = conditions.iter().find(|x| {
            let eval_result = &self.eval(router_context, &x.condition);

            if let Ok(matches) = eval_result {
                return *matches;
            }

            false
        });

        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        adapters::uaparser::{settings::UAParser, user_agent_detector::UAParserUserAgentDetector},
        core::user_agent::UserAgentDetector,
    };
    use serde_json::json;

    /// Friday, 25 December 2026.
    fn christmas() -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 12, 25, 23, 59, 0).unwrap()
    }

    #[test]
    fn numbers_compare_as_they_are_named() {
        let eval = ExpressionEvaluator::new();
        // A rule's value below, at and above today's.
        for (offset, expected) in [(-1, [false, true, false]), (0, [true, false, false]), (1, [false, false, true])] {
            for (op, expected) in ["eq", "gt", "lt"].into_iter().zip(expected) {
                let rule = |today: i32| json!({ op: today + offset });
                let month = serde_json::from_value(rule(12)).unwrap();
                let day = serde_json::from_value(rule(25)).unwrap();
                let weekday = serde_json::from_value(rule(5)).unwrap();
                let draw = serde_json::from_value(rule(40)).unwrap();
                assert_eq!(eval.eval_month(&christmas(), &month), expected, "month {op} {offset}");
                assert_eq!(eval.eval_day_of_month(&christmas(), &day), expected, "day {op} {offset}");
                assert_eq!(eval.eval_day_of_week(&christmas(), &weekday), expected, "weekday {op} {offset}");
                assert_eq!(eval.eval_draw(40, &draw), expected, "draw {op} {offset}");
            }
        }
        assert!(eval.eval_month(&christmas(), &Month::IN(vec![1, 12])));
        assert!(!eval.eval_month(&christmas(), &Month::IN(vec![1, 11])));
    }

    #[test]
    fn a_random_share_is_exact() {
        let eval = ExpressionEvaluator::new();
        let share = |rule: RND| (0..100).filter(|draw| eval.eval_draw(*draw, &rule)).count();
        assert_eq!(share(RND::LT(20)), 20);
        assert_eq!(share(RND::LT(0)), 0);
        assert_eq!(share(RND::LT(100)), 100);
        assert_eq!(share(RND::GT(20)), 79);
    }

    #[test]
    fn dates_are_read_in_both_forms() {
        let eval = ExpressionEvaluator::new();
        for (before, today, after) in [("2026-12-24", "2026-12-25", "2026-12-26"), ("20261224", "20261225", "20261226")] {
            let is = |rule: DateExpr| eval.eval_date(&christmas(), &rule);
            assert!(is(DateExpr::EQ(today.into())) && !is(DateExpr::EQ(before.into())));
            assert!(is(DateExpr::GT(before.into())) && !is(DateExpr::GT(today.into())));
            assert!(is(DateExpr::LT(after.into())) && !is(DateExpr::LT(today.into())));
            assert!(is(DateExpr::IN(vec![after.into(), today.into()])) && !is(DateExpr::IN(vec![after.into()])));
        }
        assert!(!eval.eval_date(&christmas(), &DateExpr::LT("soon".into())));
    }

    #[test]
    fn uk_is_gb() {
        let eval = ExpressionEvaluator::new();
        let country = |iso: &str| {
            let mut client = InitOnce::default(None);
            client.init_with(Some(Country { iso_code: iso.into() }));
            client
        };
        assert!(eval.eval_country(&country("GB"), &CountryExpr::EQ("UK".into())));
        assert!(eval.eval_country(&country("GB"), &CountryExpr::IN(vec!["gb".into()])));
        assert!(!eval.eval_country(&country("UA"), &CountryExpr::EQ("UK".into())));
    }

    const PIXEL: &str = "Mozilla/5.0 (Linux; Android 14; Pixel 8) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/125.0.0.0 Mobile Safari/537.36";
    const ANDROID_TABLET: &str = "Mozilla/5.0 (Linux; Android 14; SM-X710) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/125.0.0.0 Safari/537.36";
    const IPHONE: &str = "Mozilla/5.0 (iPhone; CPU iPhone OS 17_5 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/17.5 Mobile/15E148 Safari/604.1";
    const IPHONE_CHROME: &str = "Mozilla/5.0 (iPhone; CPU iPhone OS 17_5 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) CriOS/125.0.6422.80 Mobile/15E148 Safari/604.1";
    const IPAD: &str = "Mozilla/5.0 (iPad; CPU OS 16_6 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/16.6 Mobile/15E148 Safari/604.1";
    const MAC: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/17.5 Safari/605.1.15";
    const CHROMEBOOK: &str = "Mozilla/5.0 (X11; CrOS x86_64 14541.0.0) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/125.0.0.0 Safari/537.36";
    const WINDOWS_EDGE: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/125.0.0.0 Safari/537.36 Edg/125.0.0.0";
    const FIREFOX: &str = "Mozilla/5.0 (X11; Linux x86_64; rv:126.0) Gecko/20100101 Firefox/126.0";
    const GOOGLEBOT: &str = "Mozilla/5.0 (compatible; Googlebot/2.1; +http://www.google.com/bot.html)";

    #[test]
    fn names_the_dashboard_offers_match_what_visitors_use() {
        let detector = UAParserUserAgentDetector::new(&UAParser { yaml: "../data/ua-parser/regexes.yaml".into() });
        let eval = ExpressionEvaluator::new();
        let visitors = [
            PIXEL, ANDROID_TABLET, IPHONE, IPHONE_CHROME, IPAD, MAC, CHROMEBOOK, WINDOWS_EDGE, FIREFOX, GOOGLEBOT,
        ];
        let cases: [(&str, &str, &[&str]); 14] = [
            ("ua", "Chrome", &[PIXEL, ANDROID_TABLET, IPHONE_CHROME, CHROMEBOOK]),
            ("ua", "Safari", &[IPHONE, IPAD, MAC]),
            ("ua", "Mobile Safari", &[IPHONE, IPAD]),
            ("ua", "Edge", &[WINDOWS_EDGE]),
            ("ua", "Firefox", &[FIREFOX]),
            ("os", "macOS", &[MAC]),
            ("os", "Mac OS X", &[MAC]),
            ("os", "ChromeOS", &[CHROMEBOOK]),
            ("os", "iOS", &[IPHONE, IPHONE_CHROME, IPAD]),
            ("device", "Desktop", &[MAC, CHROMEBOOK, WINDOWS_EDGE, FIREFOX]),
            ("device", "Mobile", &[PIXEL, IPHONE, IPHONE_CHROME]),
            ("device", "Smartphone", &[PIXEL, IPHONE, IPHONE_CHROME]),
            ("device", "Tablet", &[ANDROID_TABLET, IPAD]),
            ("device", "iPhone", &[IPHONE, IPHONE_CHROME]),
        ];

        for user_agent in visitors {
            let (mut os, mut ua, mut device) =
                (InitOnce::default(None), InitOnce::default(None), InitOnce::default(None));
            os.init_with(Some(detector.parse_os(user_agent)));
            ua.init_with(Some(detector.parse_user_agent(user_agent)));
            device.init_with(Some(detector.parse_device(user_agent)));

            for (field, name, expected) in cases {
                for rule in [json!({ "eq": name }), json!({ "in": ["Another", name] })] {
                    let matched = match field {
                        "ua" => eval.eval_ua(&ua, &serde_json::from_value(rule).unwrap()),
                        "os" => eval.eval_os(&os, &serde_json::from_value(rule).unwrap()),
                        _ => eval.eval_device(&device, &os, &ua, &serde_json::from_value(rule).unwrap()),
                    };
                    assert_eq!(matched, expected.contains(&user_agent), "{field} {name}: {user_agent}");
                }
            }
        }
    }
}
