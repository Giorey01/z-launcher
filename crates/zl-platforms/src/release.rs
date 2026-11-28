//! Where an emulator's releases are published (RF-12): the `release` field of `emulators.json`,
//! as data, so a new source or a renamed asset needs no new APK. The meaning of every field is in
//! `docs/spec/platforms.md`; the core that asks the sources is `zl-emulators`.
//!
//! Only official upstream channels are listed: the project's own release page, its own download
//! index. A build that nobody publishes (an emulator sold only on a store) has no `release`.

use serde::{Deserialize, Serialize};

use crate::error::DbError;
use crate::model::Emulator;

/// The pattern that finds the version inside a tag or a `versionName` when a source gives none:
/// the first run of numbers separated by dots (`v1.20.4` gives `1.20.4`). A format fact: the
/// comparison in `zl-emulators` reads exactly this shape.
pub const DEFAULT_VERSION_PATTERN: &str = r"\d+(?:\.\d+)*";

/// How a source publishes its releases.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SourceKind {
    /// GitHub releases (`api.github.com`); the API gives the SHA-256 of every asset.
    Github {
        /// `owner/name` of the repository.
        repo: String,
        /// Regular expression the file name of the arm64 APK matches.
        asset: String,
        /// Whether a pre-release counts as the latest; false by default.
        #[serde(default)]
        prereleases: bool,
    },
    /// A Forgejo or Gitea forge (`/api/v1`), such as the one Eden publishes on.
    Forgejo {
        /// Host of the forge, without scheme.
        host: String,
        /// `owner/name` of the repository.
        repo: String,
        /// Regular expression the file name of the arm64 APK matches.
        asset: String,
        /// Whether a pre-release counts as the latest; false by default.
        #[serde(default)]
        prereleases: bool,
    },
    /// A page that lists the versions (a download index): the highest version found wins and the
    /// APK is at a fixed address built from it.
    Index {
        /// Address of the page.
        index_url: String,
        /// Regular expression with one group that captures a version in the page.
        list_pattern: String,
        /// Address of the arm64 APK, with `{version}` where the version goes.
        download_url: String,
    },
}

/// The official place to get the latest build of an emulator.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReleaseSource {
    /// The package the APK installs, one of the emulator's `packages`.
    pub package: String,
    /// How the releases are published.
    #[serde(flatten)]
    pub kind: SourceKind,
    /// Regular expression that finds the version in a tag and in the installed `versionName`;
    /// [`DEFAULT_VERSION_PATTERN`] when absent.
    #[serde(default)]
    pub version_pattern: Option<String>,
    /// Whether the address and the asset name were checked against the live source.
    #[serde(default)]
    pub verified: bool,
    /// What a person updating by hand should know (a flavor chosen on purpose).
    #[serde(default)]
    pub note: Option<String>,
}

impl ReleaseSource {
    /// The pattern that finds a version, the default one when the source sets none.
    pub fn version_pattern(&self) -> &str {
        self.version_pattern
            .as_deref()
            .unwrap_or(DEFAULT_VERSION_PATTERN)
    }

    /// The host the requests of this source go to, for pacing and for stopping after a refusal.
    pub fn host(&self) -> String {
        match &self.kind {
            SourceKind::Github { .. } => "api.github.com".to_string(),
            SourceKind::Forgejo { host, .. } => host.clone(),
            SourceKind::Index { index_url, .. } => host_of(index_url).to_string(),
        }
    }
}

/// The host of an `https://` address; the whole text when it has no such prefix.
fn host_of(url: &str) -> &str {
    let rest = url.strip_prefix("https://").unwrap_or(url);
    rest.split('/').next().unwrap_or(rest)
}

/// Whether `repo` is `owner/name` with no empty part and no spaces.
fn plain_repo(repo: &str) -> bool {
    let mut parts = repo.split('/');
    let ok = |p: Option<&str>| p.is_some_and(|p| !p.is_empty() && !p.contains(char::is_whitespace));
    ok(parts.next()) && ok(parts.next()) && parts.next().is_none()
}

/// Whether the repository is well formed and no field the source needs is empty, and every
/// address is `https`.
fn source_is_sound(source: &ReleaseSource) -> bool {
    match &source.kind {
        SourceKind::Github { repo, asset, .. } => plain_repo(repo) && !asset.is_empty(),
        SourceKind::Forgejo {
            host, repo, asset, ..
        } => plain_repo(repo) && !asset.is_empty() && !host.is_empty() && !host.contains('/'),
        SourceKind::Index {
            index_url,
            list_pattern,
            download_url,
        } => {
            index_url.starts_with("https://")
                && download_url.starts_with("https://")
                && download_url.contains("{version}")
                && !list_pattern.is_empty()
        }
    }
}

/// Checks the `release` of every emulator: its package is one the emulator has and its fields
/// are well formed. The patterns are compiled by the crate that uses them.
pub(crate) fn validate_releases(emulators: &[Emulator]) -> Result<(), DbError> {
    for emu in emulators {
        let Some(source) = &emu.release else { continue };
        let known = emu.packages.iter().any(|p| p.package == source.package);
        if !known || !source_is_sound(source) {
            return Err(DbError::Invalid {
                code: "bad_release_source",
                subject: emu.id.clone(),
            });
        }
    }
    Ok(())
}
