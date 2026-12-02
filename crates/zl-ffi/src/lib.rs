//! The foreign interface of the Z-Launcher core: what the Android app (through UniFFI) can call.
//!
//! A thin adapter: the logic is in `zl-core` (and the crates below it); this crate only turns its
//! types into UniFFI records and enums and exposes the [`Core`] object. Errors are codes.
#![warn(
    missing_docs,
    clippy::missing_docs_in_private_items,
    clippy::too_many_lines,
    clippy::cognitive_complexity
)]

#[macro_use]
mod mirror;
mod achievements_api;
mod appearance;
mod appearance_api;
mod backup_api;
mod captures_api;
mod core_object;
mod emulators_api;
mod error;
mod grid_zoom_api;
mod hash_api;
mod home_widgets_api;
mod jingles_api;
mod launch_screen_api;
mod meta_api;
mod orchestrator_api;
mod organize_api;
mod overlay_api;
mod pc_games_api;
mod perf_api;
mod pods_api;
mod remap_api;
mod saves_api;
mod scan;
mod screenscraper_api;
mod secrets_api;
mod sessions_api;
mod steam_api;
mod transfer_api;
mod types;

uniffi::setup_scaffolding!();

pub use achievements_api::{
    Achievement, AchievementSet, AchievementSource, AchievementsProblem, AchievementsView,
    NewUnlock, RaAccount, RaGameHit,
};
pub use appearance::*;
pub use backup_api::{
    backup_file_name, backup_is_due, backups_to_delete, default_backup_dir, list_backups,
    BackupGroup, BackupInfo, BackupKind, BackupListener, BackupName, BackupPhase, BackupPlan,
    BackupRestoreReport, BackupSummary, BackupUnmapped, BackupUnmappedKind, RestorePlan,
};
pub use captures_api::{Capture, CaptureKind, CaptureScan};
pub use core_object::Core;
pub use emulators_api::{
    ApkDownloadError, EmulatorPackage, EmulatorUpdate, LatestRelease, UpdateMode, UpdateProblem,
    UpdateState,
};
pub use error::CoreError;
pub use grid_zoom_api::{
    grid_columns, grid_level_for_pinch, grid_step_level, grid_zoom_range, GridColumns,
    GridZoomRange,
};
pub use hash_api::{HashEvent, HashListener, HashReport, HashRun, HashStatus, RomHash};
pub use home_widgets_api::HomeWidget;
pub use launch_screen_api::LaunchScreenChoice;
pub use meta_api::{
    ArtChoice, GameDetails, ImageScrapeReport, KeyCheck, ScrapeListener, ScrapeStop,
};
pub use orchestrator_api::{
    FillField, MetaConfig, MetaMode, MetaReport, MetaSource, MetaTrigger, SourceReport,
    SourceStatus,
};
pub use organize_api::{CollectionInfo, InstalledApp, SortOrder};
pub use overlay_api::{OverlayChoice, TodayPlay, TodaySession};
pub use pc_games_api::{
    PcAddResult, PcClient, PcExecutable, PcFolderExam, PcGameRequest, PcPlacement,
};
pub use perf_api::{
    perf_clamp_interval_ms, perf_default_interval_ms, perf_interval_choices, perf_pick_layer,
    perf_sampler_plan, PerfComparison, PerfDelta, PerfFrameDelta, PerfFrameStat, PerfFrameStats,
    PerfGraphPoint, PerfLive, PerfMetric, PerfMetricDelta, PerfMetricStats, PerfPush, PerfReading,
    PerfRunInfo, PerfSamplerPlan, PerfSeries, PerfStart, PerfStats, PerfValue, PerfZone,
};
pub use pods_api::{IndexEntryView, IndexStoreView, InstalledPodView, PodPreview};
pub use remap_api::{Remap, RemapButton};
pub use scan::{ScanEvent, ScanIssue, ScanListener, ScanSummary};
pub use screenscraper_api::{AccountCheck, ScreenScraperState};
pub use secrets_api::SecretStore;
pub use sessions_api::{PendingSession, PlayStats, SessionEnd, UsageEvent, UsageKind};
pub use steam_api::{
    SteamAccount, SteamFriend, SteamFriends, SteamImport, SteamPresence, SteamProblem,
};
pub use transfer_api::{
    download_file, extract_archive, http_get, http_post, TransferError, TransferListener,
};
pub use types::{
    Candidate, ClipData, Detection, Extra, ExtraValue, FolderKind, GameEntry, GameKind,
    InstalledEmulator, LaunchIntent, LibraryMode, Plan, PlatformEntry, ProfileRef, ProposedDefault,
    RawLaunchRequest, ResolvedBy, RomRoot, UriGrant,
};

/// The version of the core library, taken from the workspace package version.
#[uniffi::export]
pub fn core_version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}

/// The name of the folder the app keeps its data in, from the shared configuration.
#[uniffi::export]
pub fn data_dir_name() -> String {
    zl_config::app::DATA_DIR_NAME.to_string()
}

/// The folder suggested as ROM root at onboarding, from the shared configuration.
#[uniffi::export]
pub fn suggested_rom_folder() -> String {
    zl_config::app::SUGGESTED_ROM_FOLDER.to_string()
}

/// The tracks of the theme's music to play now, in order (empty when music is off):
/// `minute_of_day` is the local time, `seed` varies a shuffled playlist between sessions.
#[uniffi::export]
pub fn music_queue(music: MusicSetup, minute_of_day: u32, seed: u64) -> Vec<String> {
    zl_core::music_queue(&music.into(), minute_of_day, seed)
}

/// The folder of the data directory the app copies its built-in music into.
#[uniffi::export]
pub fn default_music_dir_name() -> String {
    zl_config::theme::DEFAULT_MUSIC_DIR_NAME.to_string()
}

/// The default URL for the public Pod store index.
#[uniffi::export]
pub fn default_pod_index_url() -> String {
    zl_config::pods::DEFAULT_INDEX_URL.to_string()
}

/// The family of face-button glyphs for a controller, from its vendor id, product id and name.
#[uniffi::export]
pub fn glyph_family(vendor: u32, product: u32, name: String) -> GlyphFamily {
    zl_core::glyph_family(vendor, product, &name).into()
}

/// How the sticks turn into input: the left one into focus moves (thresholds and repeat timing),
/// the right one into scrolling (dead zone, speed and curve).
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct StickTuning {
    /// How far an axis must lean (0-1) to count as pressed.
    pub press: f32,
    /// How far it must come back (0-1) to count as released.
    pub release: f32,
    /// Milliseconds before the first repeat of a held direction.
    pub repeat_delay_ms: u64,
    /// Milliseconds between the repeats after the first.
    pub repeat_rate_ms: u64,
    /// Right stick lean (0-1) below which it does not scroll.
    pub scroll_dead_zone: f32,
    /// Right stick scrolling speed at full lean, in dp per second.
    pub scroll_max_dp_per_s: f32,
    /// Exponent of the right stick response curve.
    pub scroll_curve: f32,
}

/// The sticks tuning (left stick moves, right stick scrolling), from the shared configuration.
#[uniffi::export]
pub fn stick_tuning() -> StickTuning {
    use zl_config::controller as c;
    StickTuning {
        press: c::STICK_PRESS_THRESHOLD,
        release: c::STICK_RELEASE_THRESHOLD,
        repeat_delay_ms: c::STICK_REPEAT_DELAY_MS,
        repeat_rate_ms: c::STICK_REPEAT_RATE_MS,
        scroll_dead_zone: c::SCROLL_DEAD_ZONE,
        scroll_max_dp_per_s: c::SCROLL_MAX_DP_PER_S,
        scroll_curve: c::SCROLL_CURVE,
    }
}

/// The tree URI the system folder picker should start at for a folder path, if it is on a
/// storage volume.
#[uniffi::export]
pub fn saf_tree_for_path(path: String) -> Option<String> {
    zl_platforms::saf::tree_uri_for_path(&path)
}

/// The folder path a granted tree URI stands for, if it can be told.
#[uniffi::export]
pub fn path_of_saf_tree(tree_uri: String) -> Option<String> {
    zl_platforms::saf::tree_path(&tree_uri)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The exported version is the workspace version, not a placeholder.
    #[test]
    fn version_is_the_package_version() {
        assert_eq!(core_version(), env!("CARGO_PKG_VERSION"));
        assert!(!core_version().is_empty());
    }

    /// Every button of the overlay shortcut is a button the core knows, and there are two.
    #[test]
    fn overlay_combo_names_known_buttons() {
        assert_eq!(overlay_api::overlay_combo().len(), 2);
        assert_eq!(
            zl_config::overlay::OVERLAY_COMBO.len(),
            overlay_api::overlay_combo().len()
        );
    }

    /// The stick tuning keeps a gap between pressing and releasing, or a held stick would flicker.
    #[test]
    fn stick_tuning_has_hysteresis() {
        let t = stick_tuning();
        assert!(t.release > 0.0 && t.release < t.press && t.press <= 1.0);
        assert!(t.repeat_rate_ms > 0 && t.repeat_rate_ms < t.repeat_delay_ms);
    }

    /// The right stick has a dead zone inside the stick's range, a real speed and a curve that
    /// keeps a light push slow.
    #[test]
    fn scroll_tuning_is_usable() {
        let t = stick_tuning();
        assert!(t.scroll_dead_zone > 0.0 && t.scroll_dead_zone < t.press);
        assert!(t.scroll_max_dp_per_s > 0.0);
        assert!(t.scroll_curve >= 1.0);
    }

    /// The exported folder name is the one defined in the configuration crate.
    #[test]
    fn data_dir_name_comes_from_config() {
        assert_eq!(data_dir_name(), zl_config::app::DATA_DIR_NAME);
    }

    /// A picked tree URI maps to the folder the core scans, and back.
    #[test]
    fn saf_tree_maps_to_the_scanned_folder() {
        let tree = saf_tree_for_path("/storage/emulated/0/Games".into());
        assert_eq!(
            tree.as_deref(),
            Some("content://com.android.externalstorage.documents/tree/primary%3AGames")
        );
        assert_eq!(
            path_of_saf_tree(tree.unwrap_or_default()).as_deref(),
            Some("/storage/emulated/0/Games")
        );
    }

    /// The default pod index URL comes from the configuration crate.
    #[test]
    fn default_pod_index_url_comes_from_config() {
        assert_eq!(default_pod_index_url(), zl_config::pods::DEFAULT_INDEX_URL);
    }
}
