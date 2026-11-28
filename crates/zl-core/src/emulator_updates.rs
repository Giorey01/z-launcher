//! The emulator manager's part of the service (RF-12): the list of updates, the setting for the
//! daily check and the download of an emulator's APK. The sources, the comparison and the download
//! are `zl-emulators`; this joins them to the emulator database, the data folder and the settings.

use std::path::{Path, PathBuf};

use zl_config::emulators::{AUTO_CHECK_INTERVAL_SECS, CACHE_FILE_NAME};
use zl_emulators::{
    apk_dir, check, fetch_apk, ApkError, Cache, EmulatorUpdate, Fetcher, InstalledPackage, Mode,
    Problem,
};
use zl_net::{HttpClient, HttpError};

use crate::error::CoreError;
use crate::Service;

/// Setting key of the daily check.
const KEY_AUTO_CHECK: &str = "emulator_auto_check";

/// Why an emulator's APK could not be downloaded.
#[derive(Debug)]
pub enum ApkFailure {
    /// The emulator is not in the database or has no release source.
    UnknownEmulator,
    /// The source could not name a release; the problem says why.
    NoRelease(Problem),
    /// The download or the checksum failed.
    Apk(ApkError),
}

impl Service {
    /// Where the answers of the release sources are kept.
    fn emulator_cache_path(&self) -> PathBuf {
        self.data_dir.join(CACHE_FILE_NAME)
    }

    /// The emulators that have a release source, each with its installed version (from
    /// `installed`, the apps of the device) and the latest release. `mode` says how much of the
    /// network is used; `now` is Unix seconds. The saved answers are updated.
    pub fn emulator_updates(
        &self,
        http: &dyn HttpClient,
        installed: &[InstalledPackage],
        mode: Mode,
        now: u64,
    ) -> Vec<EmulatorUpdate> {
        let path = self.emulator_cache_path();
        let mut cache = Cache::load(&path);
        let list = check(http, &self.platforms, installed, &mut cache, now, mode);
        if mode != Mode::Cached {
            // A cache that cannot be written only costs a request the next time.
            let _ = cache.save(&path);
        }
        list
    }

    /// Whether a daily check is due: the user turned it on and the last whole check is a day old
    /// (or there was none).
    pub fn emulator_updates_due(&self, now: u64) -> Result<bool, CoreError> {
        if !self.emulator_auto_check()? {
            return Ok(false);
        }
        let cache = Cache::load(&self.emulator_cache_path());
        Ok(cache.is_due(now, AUTO_CHECK_INTERVAL_SECS))
    }

    /// Whether the app checks for updates by itself once a day (on Wi-Fi); off until the user
    /// turns it on.
    pub fn emulator_auto_check(&self) -> Result<bool, CoreError> {
        Ok(self.db().setting(KEY_AUTO_CHECK)?.as_deref() == Some("1"))
    }

    /// Turns the daily check on or off.
    pub fn set_emulator_auto_check(&self, on: bool) -> Result<(), CoreError> {
        self.db()
            .set_setting(KEY_AUTO_CHECK, if on { "1" } else { "0" })?;
        Ok(())
    }

    /// Downloads the latest APK of `emulator_id` into the folder of APKs under `cache_dir` and
    /// checks it; the path of the file. `transfer(url, path)` does the download (the app shows
    /// its progress and can stop it). The release is the saved one while it is fresh, else the
    /// source is asked.
    pub fn download_emulator_apk(
        &self,
        http: &dyn HttpClient,
        emulator_id: &str,
        cache_dir: &Path,
        now: u64,
        transfer: impl FnOnce(&str, &Path) -> Result<u64, HttpError>,
    ) -> Result<PathBuf, ApkFailure> {
        let source = self
            .platforms
            .emulator(emulator_id)
            .and_then(|e| e.release.as_ref())
            .ok_or(ApkFailure::UnknownEmulator)?;
        let path = self.emulator_cache_path();
        let mut cache = Cache::load(&path);
        let found = Fetcher::new(http, &mut cache, now, Mode::Due).latest(source);
        let _ = cache.save(&path);
        let latest = found
            .latest
            .ok_or_else(|| ApkFailure::NoRelease(found.problem.unwrap_or(Problem::NotChecked)))?;
        fetch_apk(&apk_dir(cache_dir), &source.package, &latest, transfer).map_err(ApkFailure::Apk)
    }
}
