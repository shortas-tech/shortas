//! The customer guide describes every request of the public API, and no other.

use std::collections::BTreeSet;
use std::path::Path;

use super::{requests, BASE};

/// Requests in headings such as "## `GET /public/v1/routes`".
fn documented() -> BTreeSet<String> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../ui/docs/src/content/docs/api");
    let mut found = BTreeSet::new();
    for entry in std::fs::read_dir(&folder).unwrap_or_else(|e| panic!("{}: {e}", folder.display()))
    {
        let text = std::fs::read_to_string(entry.unwrap().path()).unwrap();
        for heading in text.lines().filter(|line| line.starts_with('#')) {
            let code = heading.split('`').nth(1).unwrap_or_default();
            if code.contains(" /") {
                assert!(found.insert(code.to_string()), "{code} is described twice");
            }
        }
    }
    found
}

#[test]
fn the_guide_describes_exactly_the_requests_there_are() {
    let served: BTreeSet<String> = requests()
        .iter()
        .map(|r| format!("{} {BASE}{}", r.method, r.path))
        .collect();
    let documented = documented();
    let missing: Vec<_> = served.difference(&documented).collect();
    let unknown: Vec<_> = documented.difference(&served).collect();
    assert!(
        missing.is_empty() && unknown.is_empty(),
        "The guide (ui/docs/src/content/docs/api) lacks: {missing:?}. It describes requests that don't exist: {unknown:?}"
    );
}
