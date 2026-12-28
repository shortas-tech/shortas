//! TXT challenge value proving ownership of a custom domain.
//!
//! The value depends on the domain name and the owner's email, not on the
//! domain or account ID, so deleting and re-adding a domain, or redeploying
//! with empty databases, gives the same TXT record. It is keyed with a server
//! secret so the public record cannot be tested against a list of emails.

use hmac::{Hmac, KeyInit, Mac};
use sha2::Sha256;

/// Prefix of every challenge value.
pub const TXT_CHALLENGE_PREFIX: &str = "shortas-verify=";

/// Hex characters of the HMAC kept in the value (128 bits).
const TXT_CHALLENGE_HEX_LEN: usize = 32;

/// Lowercase a domain name and remove one trailing dot.
pub fn normalize_domain_name(name: &str) -> String {
    let trimmed = name.trim();
    let without_dot = trimmed.strip_suffix('.').unwrap_or(trimmed);
    without_dot.to_ascii_lowercase()
}

/// Challenge value for `name` owned by `email`:
/// `shortas-verify=` + the first 32 hex chars of HMAC-SHA256(secret, "<name>:<email>").
///
/// The name is normalized and the email is trimmed and lowercased first.
pub fn txt_challenge_value(secret: &str, name: &str, email: &str) -> String {
    let message = format!(
        "{}:{}",
        normalize_domain_name(name),
        email.trim().to_lowercase()
    );
    let mut mac = Hmac::<Sha256>::new_from_slice(secret.as_bytes())
        .expect("HMAC accepts keys of any length");
    mac.update(message.as_bytes());
    let digest = hex::encode(mac.finalize().into_bytes());
    format!("{}{}", TXT_CHALLENGE_PREFIX, &digest[..TXT_CHALLENGE_HEX_LEN])
}

#[cfg(test)]
mod tests {
    use super::*;

    const SECRET: &str = "test-secret";

    #[test]
    fn normalizes_case_and_trailing_dot() {
        assert_eq!(normalize_domain_name("Go.Example.com."), "go.example.com");
        assert_eq!(normalize_domain_name("go.example.com"), "go.example.com");
        assert_eq!(normalize_domain_name("  Example.COM "), "example.com");
    }

    /// Customers keep this value in their DNS, so it must never change.
    #[test]
    fn value_stays_the_same_between_releases() {
        assert_eq!(
            txt_challenge_value(SECRET, "go.example.com", "a@example.com"),
            "shortas-verify=c10647c8417242fad5a186abf18fea00",
        );
    }

    #[test]
    fn same_inputs_give_same_value() {
        assert_eq!(
            txt_challenge_value(SECRET, "go.example.com", "a@example.com"),
            txt_challenge_value(SECRET, "go.example.com", "a@example.com"),
        );
    }

    #[test]
    fn equivalent_forms_give_same_value() {
        assert_eq!(
            txt_challenge_value(SECRET, "Go.Example.com.", " A@Example.com "),
            txt_challenge_value(SECRET, "go.example.com", "a@example.com"),
        );
    }

    #[test]
    fn different_email_gives_different_value() {
        assert_ne!(
            txt_challenge_value(SECRET, "go.example.com", "a@example.com"),
            txt_challenge_value(SECRET, "go.example.com", "b@example.com"),
        );
    }

    #[test]
    fn different_name_gives_different_value() {
        assert_ne!(
            txt_challenge_value(SECRET, "go.example.com", "a@example.com"),
            txt_challenge_value(SECRET, "go.example.net", "a@example.com"),
        );
    }

    #[test]
    fn different_secret_gives_different_value() {
        assert_ne!(
            txt_challenge_value(SECRET, "go.example.com", "a@example.com"),
            txt_challenge_value("other-secret", "go.example.com", "a@example.com"),
        );
    }

    #[test]
    fn value_has_expected_format() {
        let value = txt_challenge_value(SECRET, "go.example.com", "a@example.com");
        assert_eq!(value.len(), 47);
        let hex_part = value.strip_prefix(TXT_CHALLENGE_PREFIX).expect("prefix");
        assert_eq!(hex_part.len(), 32);
        assert!(hex_part.chars().all(|c| matches!(c, '0'..='9' | 'a'..='f')));
    }

    #[test]
    fn value_does_not_contain_email_or_name() {
        let value = txt_challenge_value(SECRET, "go.example.com", "a@example.com");
        assert!(!value.contains("example"));
        assert!(!value.contains('@'));
    }
}
