//! API keys: how they look, when they work and how they are rotated.

use std::fmt;

use chrono::{DateTime, Duration, Utc};
use sha2::{Digest, Sha256};
use uuid::Uuid;

use super::conversion::random_string;
use super::{ApiError, Result};

/// Tells keys from access tokens, and lets secret scanners find them.
pub const API_KEY_PREFIX: &str = "shortas_";
const ID_LENGTH: usize = 16;
const SECRET_LENGTH: usize = 43;
/// How long the old secret still works after a rotation with an overlap.
const OVERLAP_HOURS: i64 = 24;
/// Most keys a person has per workspace, not counting expired ones.
pub const MAX_KEYS: i64 = 10;
const MAX_NAME: usize = 100;

/// A key as stored: hashes, never the key itself.
#[derive(Clone, PartialEq)]
pub struct ApiKey {
    pub id: String,
    pub workspace_id: Uuid,
    /// Who created it, and as whom it acts.
    pub user_id: String,
    pub name: String,
    pub can_write: bool,
    pub secret_hash: String,
    /// The hash before the last rotation, and until when it works.
    pub previous: Option<(String, DateTime<Utc>)>,
    pub created_at: DateTime<Utc>,
    pub expires_at: Option<DateTime<Utc>>,
    pub last_used_at: Option<DateTime<Utc>>,
}

impl fmt::Debug for ApiKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ApiKey").field("id", &self.id).field("workspace_id", &self.workspace_id).finish_non_exhaustive()
    }
}

/// What a person chooses for a new key.
#[derive(Debug, Clone, Default)]
pub struct NewApiKey {
    pub name: String,
    pub can_write: bool,
    pub expires_at: Option<DateTime<Utc>>,
}

impl ApiKey {
    /// A new key, and the full key to show once.
    pub fn create(workspace_id: Uuid, user_id: &str, new: NewApiKey, now: DateTime<Utc>) -> Result<(Self, String)> {
        let name = new.name.trim();
        if name.is_empty() || name.chars().count() > MAX_NAME {
            return Err(ApiError::validation(format!("Give the key a name of 1 to {MAX_NAME} characters")));
        }
        if new.expires_at.is_some_and(|at| at <= now) {
            return Err(ApiError::validation("The expiry must be in the future"));
        }
        let id = random_string(ID_LENGTH);
        let (full, secret_hash) = new_secret(&id);
        let key = Self {
            id,
            workspace_id,
            user_id: user_id.to_string(),
            name: name.to_string(),
            can_write: new.can_write,
            secret_hash,
            previous: None,
            created_at: now,
            expires_at: new.expires_at,
            last_used_at: None,
        };
        Ok((key, full))
    }

    /// Issues a new secret and returns the full key. The old secret stops at
    /// once, or works for a day with `overlap`. An older one always stops.
    pub fn rotate(&mut self, overlap: bool, now: DateTime<Utc>) -> Result<String> {
        if self.is_expired(now) {
            return Err(ApiError::conflict("The key has expired. Create a new one."));
        }
        let (full, hash) = new_secret(&self.id);
        let old = std::mem::replace(&mut self.secret_hash, hash);
        self.previous = overlap.then(|| (old, now + Duration::hours(OVERLAP_HOURS)));
        Ok(full)
    }

    pub fn is_expired(&self, now: DateTime<Utc>) -> bool {
        self.expires_at.is_some_and(|at| at <= now)
    }

    /// Whether `presented`, the full key, works at `now`.
    pub fn accepts(&self, presented: &str, now: DateTime<Utc>) -> bool {
        let hash = hash(presented);
        let current = same(&hash, &self.secret_hash);
        let previous = self.previous.as_ref().is_some_and(|(old, until)| now < *until && same(&hash, old));
        !self.is_expired(now) && (current || previous)
    }
}

/// The ID in a full key, if it has the form of one.
pub fn api_key_id(presented: &str) -> Option<&str> {
    let (id, secret) = presented.strip_prefix(API_KEY_PREFIX)?.split_once('_')?;
    let valid = |part: &str, length: usize| part.len() == length && part.bytes().all(|b| b.is_ascii_alphanumeric());
    (valid(id, ID_LENGTH) && valid(secret, SECRET_LENGTH)).then_some(id)
}

/// The secret is long and random, so a slow password hash would add only delay.
fn hash(full: &str) -> String {
    hex::encode(Sha256::digest(full.as_bytes()))
}

fn new_secret(id: &str) -> (String, String) {
    let full = format!("{API_KEY_PREFIX}{id}_{}", random_string(SECRET_LENGTH));
    let hash = hash(&full);
    (full, hash)
}

/// Compares two hashes in a time that does not depend on where they differ.
fn same(a: &str, b: &str) -> bool {
    a.len() == b.len() && std::hint::black_box(a.bytes().zip(b.bytes()).fold(0, |acc, (x, y)| acc | (x ^ y))) == 0
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::domain::entities::ErrorCode;

    pub(crate) fn new_key(name: &str, can_write: bool) -> NewApiKey {
        NewApiKey { name: name.into(), can_write, expires_at: None }
    }

    fn create(new: NewApiKey, now: DateTime<Utc>) -> Result<(ApiKey, String)> {
        ApiKey::create(Uuid::new_v4(), "me", new, now)
    }

    #[test]
    fn a_key_names_its_id_and_is_stored_as_a_hash() {
        let now = Utc::now();
        let (key, full) = create(new_key(" Newsletter ", true), now).unwrap();
        assert_eq!(key.name, "Newsletter");
        assert_eq!(api_key_id(&full), Some(key.id.as_str()));
        assert!(key.accepts(&full, now));
        let secret = full.rsplit('_').next().unwrap();
        assert!(!key.secret_hash.contains(secret));
        let shown = format!("{key:?}");
        assert!(!shown.contains(secret) && !shown.contains(&key.secret_hash), "{shown}");
    }

    #[test]
    fn other_keys_and_malformed_ones_are_refused() {
        let now = Utc::now();
        let (key, full) = create(new_key("a", false), now).unwrap();
        let (_, other) = create(new_key("b", false), now).unwrap();
        let forged = format!("{API_KEY_PREFIX}{}_{}", key.id, "x".repeat(SECRET_LENGTH));
        assert!(!key.accepts(&other, now) && !key.accepts(&forged, now));
        assert_eq!(api_key_id(&forged), Some(key.id.as_str()));
        for bad in ["", "shortas_", "shortas_abc_def", "eyJhbGciOi.x.y", &full[1..], &format!("{full}x"), &full.replace('_', "-")] {
            assert_eq!(api_key_id(bad), None, "{bad}");
        }
    }

    #[test]
    fn expiry_ends_every_secret() {
        let now = Utc::now();
        let expires_at = Some(now + Duration::hours(1));
        let (mut key, old) = create(NewApiKey { expires_at, ..new_key("a", false) }, now).unwrap();
        let new = key.rotate(true, now).unwrap();
        assert_eq!(key.expires_at, expires_at, "rotation keeps the expiry");
        let later = now + Duration::hours(1);
        assert!(key.accepts(&old, now) && key.accepts(&new, now));
        assert!(!key.accepts(&old, later) && !key.accepts(&new, later));
        assert_eq!(key.rotate(true, later).unwrap_err().code, ErrorCode::Conflict);
    }

    #[test]
    fn rotation_with_overlap_keeps_only_the_last_secret_for_a_day() {
        let now = Utc::now();
        let (mut key, first) = create(new_key("a", true), now).unwrap();
        let second = key.rotate(true, now).unwrap();
        let day = now + Duration::hours(24);
        assert!(key.accepts(&first, day - Duration::seconds(1)) && !key.accepts(&first, day));
        assert!(key.accepts(&second, day) && key.can_write && key.name == "a");

        let third = key.rotate(true, now + Duration::hours(1)).unwrap();
        let after = now + Duration::hours(2);
        assert!(!key.accepts(&first, after) && key.accepts(&second, after) && key.accepts(&third, after));
    }

    #[test]
    fn rotation_after_a_leak_stops_every_old_secret() {
        let now = Utc::now();
        let (mut key, first) = create(new_key("a", true), now).unwrap();
        let second = key.rotate(true, now).unwrap();
        let third = key.rotate(false, now).unwrap();
        assert!(!key.accepts(&first, now) && !key.accepts(&second, now) && key.accepts(&third, now));
    }

    #[test]
    fn names_and_expiries_are_checked() {
        let now = Utc::now();
        for bad in ["", "   ", &"x".repeat(101)] {
            assert_eq!(create(new_key(bad, false), now).unwrap_err().code, ErrorCode::ValidationError);
        }
        let past = NewApiKey { expires_at: Some(now), ..new_key("a", false) };
        assert_eq!(create(past, now).unwrap_err().code, ErrorCode::ValidationError);
    }
}
