//! A download index: a page that lists the published versions (RetroArch's build server lists
//! one folder per version). The highest version in the page is the latest; the APK is at a fixed
//! address that has the version in it. Such an index gives no date, notes, size or checksum.

use regex::Regex;

use crate::model::{LatestRelease, Problem};
use crate::version::Version;

/// The latest release listed in `page`: the highest version `list_pattern` captures, with the
/// APK at `download_url` (`{version}` replaced).
pub(super) fn latest(
    page: &str,
    list_pattern: &str,
    download_url: &str,
) -> Result<LatestRelease, Problem> {
    let pattern = Regex::new(list_pattern).map_err(|_| Problem::BadSource)?;
    let best = pattern
        .captures_iter(page)
        .filter_map(|c| c.get(1).map(|m| m.as_str()))
        .filter_map(|text| Version::parse(text).map(|v| (v, text)))
        .max_by(|a, b| a.0.cmp(&b.0))
        .map(|(_, text)| text.to_string())
        .ok_or(Problem::BadResponse)?;
    let url = download_url.replace("{version}", &best);
    let file = url.rsplit('/').next().unwrap_or(&url).to_string();
    Ok(LatestRelease {
        tag: best.clone(),
        version: best,
        published: None,
        changelog: None,
        asset_name: file,
        download_url: url,
        size: None,
        sha256: None,
    })
}
