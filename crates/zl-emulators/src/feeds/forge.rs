//! Releases of a forge: GitHub, Forgejo and Gitea answer with the same JSON shape (a tag, notes,
//! a date and a list of assets), so one reader covers them. GitHub also gives each asset's
//! SHA-256 (`digest`); the Forgejo forges do not.

use regex::Regex;
use serde::Deserialize;
use zl_config::emulators::CHANGELOG_EXCERPT_CHARS;

use crate::model::{LatestRelease, Problem};

/// A release as the forge writes it; only what the manager reads.
#[derive(Debug, Deserialize)]
struct Release {
    /// The git tag.
    tag_name: String,
    /// The release notes.
    #[serde(default)]
    body: Option<String>,
    /// Publication time, ISO 8601.
    #[serde(default)]
    published_at: Option<String>,
    /// A draft is not public yet.
    #[serde(default)]
    draft: bool,
    /// The files.
    #[serde(default)]
    assets: Vec<Asset>,
}

/// One file of a release.
#[derive(Debug, Deserialize)]
struct Asset {
    /// File name.
    name: String,
    /// Where it is downloaded from.
    browser_download_url: String,
    /// Size in bytes; a forge that does not know says 0.
    #[serde(default)]
    size: u64,
    /// `sha256:<hex>`, on GitHub.
    #[serde(default)]
    digest: Option<String>,
}

/// The address of the latest release under `base` (`.../repos/owner/name`): the one the forge
/// calls latest (never a pre-release or a draft), or the newest of any kind when pre-releases
/// count.
pub(super) fn releases_url(base: &str, prereleases: bool) -> String {
    if prereleases {
        format!("{base}/releases?per_page=1&limit=1")
    } else {
        format!("{base}/releases/latest")
    }
}

/// The latest release in `body`, with the APK that matches `asset`.
pub(super) fn latest(
    body: &str,
    asset: &str,
    prereleases: bool,
    version_pattern: &str,
) -> Result<LatestRelease, Problem> {
    let release = read_release(body, prereleases)?;
    let asset_pattern = Regex::new(asset).map_err(|_| Problem::BadSource)?;
    let version_pattern = Regex::new(version_pattern).map_err(|_| Problem::BadSource)?;
    let file = release
        .assets
        .iter()
        .find(|a| asset_pattern.is_match(&a.name))
        .ok_or(Problem::NoAsset)?;
    Ok(LatestRelease {
        version: version_text(&release.tag_name, &version_pattern),
        published: release.published_at.as_deref().and_then(day_of),
        changelog: release.body.as_deref().and_then(excerpt),
        asset_name: file.name.clone(),
        download_url: file.browser_download_url.clone(),
        size: Some(file.size).filter(|s| *s > 0),
        sha256: file.digest.as_deref().and_then(sha256_of),
        tag: release.tag_name,
    })
}

/// The version text of a tag: what the pattern finds, the tag itself when nothing is found.
fn version_text(tag: &str, pattern: &Regex) -> String {
    pattern
        .captures(tag)
        .and_then(|c| c.get(1).or_else(|| c.get(0)))
        .map_or_else(|| tag.to_string(), |m| m.as_str().to_string())
}

/// Reads one release from a single object, or the first one that is not a draft of a list.
fn read_release(body: &str, list: bool) -> Result<Release, Problem> {
    let bad = |_| Problem::BadResponse;
    if list {
        let all: Vec<Release> = serde_json::from_str(body).map_err(bad)?;
        all.into_iter()
            .find(|r| !r.draft)
            .ok_or(Problem::BadResponse)
    } else {
        serde_json::from_str(body).map_err(bad)
    }
}

/// The day of an ISO 8601 time (`2026-05-16T10:00:00Z` gives `2026-05-16`).
fn day_of(time: &str) -> Option<String> {
    let day = time.get(..10)?;
    let b = day.as_bytes();
    let shaped =
        b[4] == b'-' && b[7] == b'-' && day.chars().filter(char::is_ascii_digit).count() == 8;
    shaped.then(|| day.to_string())
}

/// The first part of the release notes: tidied, cut at [`CHANGELOG_EXCERPT_CHARS`].
fn excerpt(notes: &str) -> Option<String> {
    let text = notes.replace("\r\n", "\n");
    let text = text.trim();
    if text.is_empty() {
        return None;
    }
    if text.chars().count() <= CHANGELOG_EXCERPT_CHARS {
        return Some(text.to_string());
    }
    let cut: String = text.chars().take(CHANGELOG_EXCERPT_CHARS).collect();
    Some(format!("{}...", cut.trim_end()))
}

/// The 64 hex digits of a `sha256:<hex>` digest, lowercase; `None` for another algorithm or a
/// malformed value.
fn sha256_of(digest: &str) -> Option<String> {
    let hex = digest.strip_prefix("sha256:")?.to_ascii_lowercase();
    (hex.len() == 64 && hex.bytes().all(|b| b.is_ascii_hexdigit())).then_some(hex)
}
