//! Standard Webhooks signature verification, as Polar signs its deliveries.
//!
//! The signed content is `{webhook-id}.{webhook-timestamp}.{body}`, and
//! `webhook-signature` holds one or more space-separated `v1,<base64 HMAC-SHA256>`.
//! Polar's signing key depends on when the endpoint was created: newer
//! endpoints use the standard key (the base64 after `whsec_`), older ones the
//! bytes of the whole secret string. Both are tried, as Polar's SDKs do.

use base64::{engine::general_purpose::STANDARD, Engine};
use chrono::{DateTime, Utc};
use hmac::{Hmac, KeyInit, Mac};
use sha2::Sha256;

/// How far a delivery's timestamp may be from now.
pub const WEBHOOK_TOLERANCE_SECS: i64 = 5 * 60;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WebhookError {
    MissingHeader(&'static str),
    BadTimestamp,
    StaleTimestamp,
    BadSignature,
}

/// The three Standard Webhooks headers of a delivery.
pub struct WebhookHeaders<'a> {
    pub id: Option<&'a str>,
    pub timestamp: Option<&'a str>,
    pub signature: Option<&'a str>,
}

fn keys(secret: &str) -> Vec<Vec<u8>> {
    let mut keys = Vec::new();
    if let Ok(key) = STANDARD.decode(secret.strip_prefix("whsec_").unwrap_or(secret)) {
        keys.push(key);
    }
    keys.push(secret.as_bytes().to_vec());
    keys
}

/// Check a delivery against `secret` at time `now`.
pub fn verify_webhook(secret: &str, headers: &WebhookHeaders<'_>, body: &[u8], now: DateTime<Utc>) -> Result<(), WebhookError> {
    let id = headers.id.ok_or(WebhookError::MissingHeader("webhook-id"))?;
    let timestamp = headers.timestamp.ok_or(WebhookError::MissingHeader("webhook-timestamp"))?;
    let signatures = headers.signature.ok_or(WebhookError::MissingHeader("webhook-signature"))?;

    let sent: i64 = timestamp.trim().parse().map_err(|_| WebhookError::BadTimestamp)?;
    if (now.timestamp() - sent).abs() > WEBHOOK_TOLERANCE_SECS {
        return Err(WebhookError::StaleTimestamp);
    }

    let candidates: Vec<Vec<u8>> = signatures
        .split_whitespace()
        .filter_map(|s| s.strip_prefix("v1,"))
        .filter_map(|s| STANDARD.decode(s).ok())
        .collect();
    for key in keys(secret) {
        let mut mac = Hmac::<Sha256>::new_from_slice(&key).expect("HMAC takes keys of any length");
        mac.update(id.as_bytes());
        mac.update(b".");
        mac.update(timestamp.as_bytes());
        mac.update(b".");
        mac.update(body);
        // verify_slice compares in constant time.
        if candidates.iter().any(|c| mac.clone().verify_slice(c).is_ok()) {
            return Ok(());
        }
    }
    Err(WebhookError::BadSignature)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A secret in the standard `whsec_<base64>` form.
    pub(crate) const SECRET: &str = "whsec_MfKQ9r8GKYqrTwjUPD8ILPZIo2LaLaSw";

    pub(crate) fn sign(key: &[u8], id: &str, ts: i64, body: &[u8]) -> String {
        let mut mac = Hmac::<Sha256>::new_from_slice(key).unwrap();
        mac.update(format!("{id}.{ts}.").as_bytes());
        mac.update(body);
        format!("v1,{}", STANDARD.encode(mac.finalize().into_bytes()))
    }

    pub(crate) fn standard_key() -> Vec<u8> {
        STANDARD.decode(SECRET.strip_prefix("whsec_").unwrap()).unwrap()
    }

    fn check(secret: &str, id: Option<&str>, ts: Option<&str>, sig: Option<&str>, body: &[u8], now: i64) -> Result<(), WebhookError> {
        let headers = WebhookHeaders { id, timestamp: ts, signature: sig };
        verify_webhook(secret, &headers, body, DateTime::from_timestamp(now, 0).unwrap())
    }

    const BODY: &[u8] = br#"{"type":"subscription.active","data":{}}"#;
    const NOW: i64 = 1_796_000_000;

    /// Computed with OpenSSL, so a mistake shared by `sign` and the check shows.
    #[test]
    fn a_signature_computed_elsewhere_is_valid() {
        let sig = "v1,pfv++GNmF0krSIxDjqIxR1du/C/KCzHOh9C67TOg3Hs=";
        assert_eq!(sign(&standard_key(), "msg_1", NOW, BODY), sig);
        assert_eq!(check(SECRET, Some("msg_1"), Some(&NOW.to_string()), Some(sig), BODY, NOW), Ok(()));
    }

    #[test]
    fn valid_with_standard_key() {
        let sig = sign(&standard_key(), "msg_1", NOW, BODY);
        assert_eq!(check(SECRET, Some("msg_1"), Some(&NOW.to_string()), Some(&sig), BODY, NOW), Ok(()));
    }

    #[test]
    fn valid_with_legacy_key() {
        let sig = sign(SECRET.as_bytes(), "msg_1", NOW, BODY);
        assert_eq!(check(SECRET, Some("msg_1"), Some(&NOW.to_string()), Some(&sig), BODY, NOW), Ok(()));
    }

    #[test]
    fn any_of_several_signatures() {
        let good = sign(&standard_key(), "msg_1", NOW, BODY);
        let header = format!("v1,AAAA v2,ignored {good}");
        assert_eq!(check(SECRET, Some("msg_1"), Some(&NOW.to_string()), Some(&header), BODY, NOW), Ok(()));
    }

    #[test]
    fn tampered_body() {
        let sig = sign(&standard_key(), "msg_1", NOW, BODY);
        let res = check(SECRET, Some("msg_1"), Some(&NOW.to_string()), Some(&sig), b"{\"type\":\"x\"}", NOW);
        assert_eq!(res, Err(WebhookError::BadSignature));
    }

    #[test]
    fn tampered_id() {
        let sig = sign(&standard_key(), "msg_1", NOW, BODY);
        assert_eq!(check(SECRET, Some("msg_2"), Some(&NOW.to_string()), Some(&sig), BODY, NOW), Err(WebhookError::BadSignature));
    }

    #[test]
    fn wrong_secret() {
        let sig = sign(b"another secret", "msg_1", NOW, BODY);
        assert_eq!(check(SECRET, Some("msg_1"), Some(&NOW.to_string()), Some(&sig), BODY, NOW), Err(WebhookError::BadSignature));
    }

    #[test]
    fn stale_and_future_timestamps() {
        for sent in [NOW - WEBHOOK_TOLERANCE_SECS - 1, NOW + WEBHOOK_TOLERANCE_SECS + 1] {
            let sig = sign(&standard_key(), "msg_1", sent, BODY);
            assert_eq!(check(SECRET, Some("msg_1"), Some(&sent.to_string()), Some(&sig), BODY, NOW), Err(WebhookError::StaleTimestamp));
        }
        let edge = NOW - WEBHOOK_TOLERANCE_SECS;
        let sig = sign(&standard_key(), "msg_1", edge, BODY);
        assert_eq!(check(SECRET, Some("msg_1"), Some(&edge.to_string()), Some(&sig), BODY, NOW), Ok(()));
    }

    #[test]
    fn missing_and_malformed_headers() {
        let ts = NOW.to_string();
        assert_eq!(check(SECRET, None, Some(&ts), Some("v1,x"), BODY, NOW), Err(WebhookError::MissingHeader("webhook-id")));
        assert_eq!(check(SECRET, Some("m"), None, Some("v1,x"), BODY, NOW), Err(WebhookError::MissingHeader("webhook-timestamp")));
        assert_eq!(check(SECRET, Some("m"), Some(&ts), None, BODY, NOW), Err(WebhookError::MissingHeader("webhook-signature")));
        assert_eq!(check(SECRET, Some("m"), Some("soon"), Some("v1,x"), BODY, NOW), Err(WebhookError::BadTimestamp));
        assert_eq!(check(SECRET, Some("m"), Some(&ts), Some("v1,not-base64!"), BODY, NOW), Err(WebhookError::BadSignature));
    }
}
