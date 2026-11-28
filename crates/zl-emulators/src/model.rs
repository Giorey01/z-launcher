//! What the manager tells the app: the latest release of an emulator, whether the installed one is
//! behind, and why a source could not be read. Structured codes only: the app writes the words.

use serde::{Deserialize, Serialize};

/// The latest build an official source publishes for one emulator.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LatestRelease {
    /// The tag or version text as the source writes it.
    pub tag: String,
    /// The version found in the tag (`1.20.4` for `v1.20.4`); the tag itself when none is found.
    pub version: String,
    /// The day it was published (`2026-05-16`), when the source says.
    pub published: Option<String>,
    /// The first part of the release notes, when the source has any.
    pub changelog: Option<String>,
    /// File name of the APK.
    pub asset_name: String,
    /// Address the APK is downloaded from.
    pub download_url: String,
    /// Size of the APK in bytes, when the source says.
    pub size: Option<u64>,
    /// SHA-256 of the APK as 64 lowercase hex digits, when the source gives one.
    pub sha256: Option<String>,
}

/// An app of the device the manager asks about: what `PackageManager` says of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstalledPackage {
    /// The package name.
    pub package: String,
    /// Its `versionName`; absent when the app declares none.
    pub version_name: Option<String>,
    /// Its `versionCode`.
    pub version_code: i64,
}

/// Where an emulator stands against its latest release.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpdateState {
    /// The installed version is the latest or newer (a nightly of the same line).
    UpToDate,
    /// A newer release is published.
    UpdateAvailable,
    /// The emulator is not on the device; the release can be installed.
    NotInstalled,
    /// The versions could not be compared; see the problem.
    Unknown,
    /// The source could not be read; see the problem.
    SourceError,
}

/// Why a state is not a plain answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Problem {
    /// The source was not asked: only the saved answers were read and this emulator has none.
    NotChecked,
    /// The installed version or the published one has no number to compare.
    VersionUnreadable,
    /// The server could not be reached.
    Network,
    /// The server refused for asking too much (GitHub allows an anonymous client 60 requests an hour).
    RateLimited,
    /// The repository, the release or the page is not there.
    NotFound,
    /// The answer is not what the source's kind should give.
    BadResponse,
    /// The latest release has no APK that matches the asset pattern.
    NoAsset,
    /// A pattern of the source in the database does not compile.
    BadSource,
}

/// One emulator with a release source, as the "Updates" list shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmulatorUpdate {
    /// Id of the emulator in the database.
    pub emulator_id: String,
    /// Display name.
    pub name: String,
    /// The package the update installs.
    pub package: String,
    /// Whether the source was checked against the live one when it was added.
    pub verified: bool,
    /// What a person updating by hand should know, in English.
    pub note: Option<String>,
    /// The installed version as the app writes it; absent when not installed.
    pub installed_version: Option<String>,
    /// The latest release, from the saved answer when the source could not be read now.
    pub latest: Option<LatestRelease>,
    /// Where the emulator stands.
    pub state: UpdateState,
    /// Why the state is [`UpdateState::Unknown`] or [`UpdateState::SourceError`].
    pub problem: Option<Problem>,
}
