//! Looks for a newer release on GitHub. The app only says that one exists and opens its page; it downloads and
//! installs nothing. Preferences can turn the check off.

use crate::model::Settings;
use std::time::Duration;

/// The project's releases, newest first. GitHub leaves drafts out for a caller who is not signed in.
pub const API: &str = "https://api.github.com/repos/darthgoldstein/insomnia-rs/releases?per_page=30";
/// Where a release's page is. The link is built from the version number, never taken from the answer.
const PAGE: &str = "https://github.com/darthgoldstein/insomnia-rs/releases/tag/";
/// Sent with the check, in place of the user agent set for requests, so nothing of the user's goes along.
const AGENT: &str = concat!("rustomnia/", env!("CARGO_PKG_VERSION"));

/// The page of the release with this version.
pub fn page(version: &str) -> String {
    format!("{PAGE}v{version}")
}

/// `v1.2.3` or `1.2.3` as numbers, or `None` for anything else.
fn parse(tag: &str) -> Option<(u64, u64, u64)> {
    let mut parts = tag.strip_prefix('v').unwrap_or(tag).split('.');
    let mut number = || parts.next()?.parse().ok();
    let version = (number()?, number()?, number()?);
    parts.next().is_none().then_some(version)
}

/// The highest version above `current` in GitHub's list of releases. Pre-releases count, since every release
/// before 1.0 is one; drafts and tags that are not `vX.Y.Z` do not.
pub fn newer(list: &str, current: &str) -> Option<String> {
    #[derive(serde::Deserialize)]
    struct Release {
        tag_name: String,
        #[serde(default)]
        draft: bool,
    }
    let current = parse(current)?;
    let releases: Vec<Release> = serde_json::from_str(list).ok()?;
    releases
        .iter()
        .filter(|r| !r.draft)
        .filter_map(|r| parse(&r.tag_name))
        .filter(|v| *v > current)
        .max()
        .map(|(major, minor, patch)| format!("{major}.{minor}.{patch}"))
}

/// Ask `url` for the releases, through the proxy set in Preferences, and return a version newer than this
/// build's. Offline, refused or unreadable all mean `None`: a failed check is not worth a message.
pub fn check(url: &str, settings: &Settings) -> Option<String> {
    let mut builder = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(10))
        .user_agent(AGENT);
    if !settings.proxy.trim().is_empty()
        && let Ok(proxy) = reqwest::Proxy::all(settings.proxy.trim())
    {
        builder = builder.proxy(proxy.no_proxy(reqwest::NoProxy::from_string(settings.no_proxy.trim())));
    }
    let answer = builder.build().ok()?.get(url).send().ok()?;
    newer(&answer.error_for_status().ok()?.text().ok()?, env!("CARGO_PKG_VERSION"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_highest_newer_version_wins() {
        let list = r#"[{"tag_name":"v0.2.0","prerelease":true},{"tag_name":"v0.10.1"},{"tag_name":"v0.3.0"}]"#;
        assert_eq!(newer(list, "0.1.0").as_deref(), Some("0.10.1"));
        assert_eq!(newer(list, "0.10.1"), None);
        assert_eq!(newer(list, "1.0.0"), None);
    }

    #[test]
    fn drafts_and_other_tags_are_skipped() {
        let list = r#"[{"tag_name":"v9.0.0","draft":true},{"tag_name":"nightly"},{"tag_name":"v2.0"},
            {"tag_name":"v2.0.0.1"},{"tag_name":"v2.0.0-rc1"}]"#;
        assert_eq!(newer(list, "0.1.0"), None);
    }

    #[test]
    fn an_answer_that_is_not_a_list_of_releases_means_nothing_newer() {
        assert_eq!(newer(r#"{"message":"rate limited"}"#, "0.1.0"), None);
        assert_eq!(newer("[]", "not a version"), None);
    }

    #[test]
    fn the_page_is_built_from_the_version() {
        assert_eq!(
            page("0.2.0"),
            "https://github.com/darthgoldstein/insomnia-rs/releases/tag/v0.2.0"
        );
    }

    #[test]
    fn a_check_that_cannot_connect_says_nothing() {
        let settings = Settings {
            proxy: "http://127.0.0.1:1".into(),
            ..Settings::default()
        };
        assert_eq!(check("http://releases.invalid/", &settings), None);
    }
}
