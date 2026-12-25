//! Asks GitHub once per run whether a newer Raspberry X release exists.
//!
//! One small HTTPS request when the app starts (only if the setting is on),
//! nothing in the background afterwards. The answer is kept for the rest of
//! the run, so reopening the window from the tray does not ask again.

use std::sync::Mutex;

const LATEST: &str = "https://api.github.com/repos/mih7ael/raspberry-x-launcher/releases/latest";

/// `None` until checked; then `Some(newer version)` or `Some(None)`.
static RESULT: Mutex<Option<Option<String>>> = Mutex::new(None);

/// "v1.2.3" / "1.2.3" -> (1, 2, 3). Anything else is ignored.
fn parse(v: &str) -> Option<(u32, u32, u32)> {
    let v = v.trim().trim_start_matches(['v', 'V']);
    let v = v.split(['-', '+']).next()?;
    let mut it = v.split('.').map(|p| p.parse::<u32>().ok());
    let r = (it.next()??, it.next().unwrap_or(Some(0))?, it.next().unwrap_or(Some(0))?);
    if it.next().is_some() {
        return None;
    }
    Some(r)
}

/// The newer version from a GitHub "latest release" answer, if there is one.
fn newer_from(body: &[u8], current: &str) -> Option<String> {
    let json: serde_json::Value = serde_json::from_slice(body).ok()?;
    if json.get("draft").and_then(|d| d.as_bool()) == Some(true) || json.get("prerelease").and_then(|d| d.as_bool()) == Some(true) {
        return None;
    }
    let tag = json.get("tag_name")?.as_str()?;
    let latest = parse(tag)?;
    (latest > parse(current)?).then(|| tag.trim().trim_start_matches(['v', 'V']).to_string())
}

/// Check once per run. Errors (offline, GitHub down) just mean "no update".
pub fn check(current: &str) -> Option<String> {
    if let Some(done) = RESULT.lock().ok().and_then(|r| r.clone()) {
        return done;
    }
    check_now(current).unwrap_or_else(|| {
        if let Ok(mut r) = RESULT.lock() {
            *r = Some(None);
        }
        None
    })
}

/// Ask GitHub now. `None`: it cannot be reached. `Some(None)`: this is the newest version.
pub fn check_now(current: &str) -> Option<Option<String>> {
    let body = crate::net::get(LATEST, 512 * 1024).ok()??;
    let found = newer_from(&body, current);
    if let Ok(mut r) = RESULT.lock() {
        *r = Some(found.clone());
    }
    Some(found)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions() {
        assert_eq!(parse("v1.0.0"), Some((1, 0, 0)));
        assert_eq!(parse("1.2"), Some((1, 2, 0)));
        assert_eq!(parse("v1.10.3-beta"), Some((1, 10, 3)));
        assert_eq!(parse("latest"), None);
        let rel = |tag: &str| format!(r#"{{"tag_name":"{tag}","draft":false,"prerelease":false}}"#).into_bytes();
        assert_eq!(newer_from(&rel("v1.0.1"), "1.0.0").as_deref(), Some("1.0.1"));
        assert_eq!(newer_from(&rel("v1.10.0"), "1.9.0").as_deref(), Some("1.10.0"));
        assert_eq!(newer_from(&rel("v1.0.0"), "1.0.0"), None);
        assert_eq!(newer_from(&rel("v0.9.0"), "1.0.0"), None);
        assert_eq!(newer_from(br#"{"tag_name":"v2.0.0","prerelease":true}"#, "1.0.0"), None);
        assert_eq!(newer_from(b"not json", "1.0.0"), None);
    }

    /// Real request to GitHub. Run with `cargo test -- --ignored live`.
    #[test]
    #[ignore]
    fn live_check() {
        let body = crate::net::get(LATEST, 512 * 1024).unwrap().unwrap();
        assert_eq!(newer_from(&body, "0.0.1").is_some(), true);
        assert_eq!(newer_from(&body, "999.0.0"), None);
    }
}
