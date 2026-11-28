//! The emulator manager half of the [`Core`] object (RF-12): the list of updates, the daily-check
//! setting and the download of an emulator's APK. The app turns the file into an installer
//! session; nothing here installs anything.

use std::path::Path;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use zl_core as core;
use zl_net::HttpError;

use crate::core_object::Core;
use crate::error::CoreError;
use crate::transfer_api::{client, download_with_listener, TransferListener};

/// Result of a core call.
type Res<T> = Result<T, CoreError>;

mirror_enum! {
    /// How much of the network a check may use.
    UpdateMode <=> core::UpdateMode { Cached, Due, Force }
}
mirror_enum! {
    /// Where an emulator stands against its latest release.
    UpdateState <=> core::UpdateState {
        UpToDate, UpdateAvailable, NotInstalled, Unknown, SourceError
    }
}
mirror_enum! {
    /// Why a state is not a plain answer.
    UpdateProblem <=> core::UpdateProblem {
        NotChecked, VersionUnreadable, Network, RateLimited, NotFound, BadResponse, NoAsset,
        BadSource
    }
}
mirror_record! {
    /// An app of the device, as `PackageManager` describes it.
    EmulatorPackage <=> core::InstalledPackage {
        /// The package name.
        plain package: String,
        /// Its `versionName`.
        opt version_name: String,
        /// Its `versionCode`.
        plain version_code: i64,
    }
}
mirror_record! {
    /// The latest build an official source publishes.
    LatestRelease <=> core::LatestRelease {
        /// The tag as the source writes it.
        plain tag: String,
        /// The version found in the tag.
        plain version: String,
        /// The day it was published (`2026-05-16`).
        opt published: String,
        /// The first part of the release notes.
        opt changelog: String,
        /// File name of the APK.
        plain asset_name: String,
        /// Where the APK is downloaded from.
        plain download_url: String,
        /// Size of the APK in bytes.
        opt size: u64,
        /// SHA-256 of the APK (64 lowercase hex digits), when the source gives one.
        opt sha256: String,
    }
}
mirror_record! {
    /// One emulator with a release source, as the Updates list shows it.
    EmulatorUpdate <=> core::EmulatorUpdate {
        /// Id of the emulator.
        plain emulator_id: String,
        /// Display name.
        plain name: String,
        /// The package an update installs.
        plain package: String,
        /// Whether the source was checked against the live one.
        plain verified: bool,
        /// What a person updating by hand should know, in English.
        opt note: String,
        /// The installed version; absent when not installed.
        opt installed_version: String,
        /// The latest release, from the saved answer when the source could not be read.
        opt latest: LatestRelease,
        /// Where the emulator stands.
        plain state: UpdateState,
        /// Why the state is unknown or an error.
        opt problem: UpdateProblem,
    }
}

/// Why an emulator's APK could not be downloaded.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error, uniffi::Error)]
pub enum ApkDownloadError {
    /// The emulator has no release source.
    #[error("unknown_emulator")]
    UnknownEmulator,
    /// The source could not name a release.
    #[error("no_release {problem:?}")]
    NoRelease {
        /// Why.
        problem: UpdateProblem,
    },
    /// The server could not be reached or the connection dropped.
    #[error("network: {detail}")]
    Network {
        /// What the transport said, for the log.
        detail: String,
    },
    /// The server answered with this status.
    #[error("status {code}")]
    Status {
        /// The HTTP status.
        code: u16,
    },
    /// Stopped because the user asked.
    #[error("cancelled")]
    Cancelled,
    /// The file is not the one the source published; it was deleted.
    #[error("checksum_mismatch")]
    ChecksumMismatch,
    /// Reading or writing a file failed.
    #[error("io: {detail}")]
    Io {
        /// What the system said.
        detail: String,
    },
}

impl From<core::ApkFailure> for ApkDownloadError {
    fn from(e: core::ApkFailure) -> Self {
        match e {
            core::ApkFailure::UnknownEmulator => Self::UnknownEmulator,
            core::ApkFailure::NoRelease(problem) => Self::NoRelease {
                problem: problem.into(),
            },
            core::ApkFailure::Apk(core::ApkError::ChecksumMismatch) => Self::ChecksumMismatch,
            core::ApkFailure::Apk(core::ApkError::Io(detail)) => Self::Io { detail },
            core::ApkFailure::Apk(core::ApkError::Transfer(e)) => match e {
                HttpError::Status(code) => Self::Status { code },
                HttpError::Cancelled => Self::Cancelled,
                HttpError::Io(detail) => Self::Io { detail },
                HttpError::Network(detail) | HttpError::MaxRetriesExceeded(detail) => {
                    Self::Network { detail }
                }
            },
        }
    }
}

/// Seconds since the Unix epoch.
fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

#[uniffi::export]
impl Core {
    /// The emulators that have a release source, each with its installed version (from
    /// `installed`, the apps of the device) and the latest release; updates first. `mode` says
    /// how much of the network is used.
    pub fn emulator_updates(
        &self,
        installed: Vec<EmulatorPackage>,
        mode: UpdateMode,
    ) -> Vec<EmulatorUpdate> {
        let installed: Vec<core::InstalledPackage> =
            installed.into_iter().map(Into::into).collect();
        let list = self
            .service()
            .emulator_updates(client(), &installed, mode.into(), now());
        list.into_iter().map(Into::into).collect()
    }

    /// Whether the daily check is due: turned on, and the last whole check is a day old.
    pub fn emulator_updates_due(&self) -> Res<bool> {
        Ok(self.service().emulator_updates_due(now())?)
    }

    /// Whether the app checks for updates by itself once a day on Wi-Fi.
    pub fn emulator_auto_check(&self) -> Res<bool> {
        Ok(self.service().emulator_auto_check()?)
    }

    /// Turns the daily check on or off.
    pub fn set_emulator_auto_check(&self, on: bool) -> Res<()> {
        Ok(self.service().set_emulator_auto_check(on)?)
    }

    /// Downloads the latest APK of the emulator into the APK folder under `cache_dir` and checks
    /// it against the source's checksum; the path of the file. A stopped or failed download
    /// leaves a part that the next call resumes.
    pub fn download_emulator_apk(
        &self,
        emulator_id: String,
        cache_dir: String,
        listener: Arc<dyn TransferListener>,
    ) -> Result<String, ApkDownloadError> {
        let path = self.service().download_emulator_apk(
            client(),
            &emulator_id,
            Path::new(&cache_dir),
            now(),
            |url, dest| download_with_listener(url, dest, &[], listener.as_ref()),
        )?;
        Ok(path.to_string_lossy().into_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stop_the_user_asked_is_not_reported_as_a_failure_of_the_network() {
        let stopped = core::ApkFailure::Apk(core::ApkError::Transfer(HttpError::Cancelled));
        assert_eq!(ApkDownloadError::from(stopped), ApkDownloadError::Cancelled);
    }

    #[test]
    fn every_failure_keeps_its_own_code() {
        let status = core::ApkFailure::Apk(core::ApkError::Transfer(HttpError::Status(503)));
        assert_eq!(
            ApkDownloadError::from(status),
            ApkDownloadError::Status { code: 503 }
        );
        let mismatch = core::ApkFailure::Apk(core::ApkError::ChecksumMismatch);
        assert_eq!(
            ApkDownloadError::from(mismatch),
            ApkDownloadError::ChecksumMismatch
        );
        let none = core::ApkFailure::NoRelease(core::UpdateProblem::RateLimited);
        assert_eq!(
            ApkDownloadError::from(none),
            ApkDownloadError::NoRelease {
                problem: UpdateProblem::RateLimited
            }
        );
        assert_eq!(
            ApkDownloadError::from(core::ApkFailure::UnknownEmulator),
            ApkDownloadError::UnknownEmulator
        );
    }
}
