//! The application service of Z-Launcher: everything the apps do with the library, in one place
//! and without any Android type. It joins the database (`zl-db`), the scanner (`zl-library`) and
//! the platform and emulator data (`zl-platforms`): roots (with their SAF tree), scanning,
//! platforms and games to show, the emulator assignment, launch planning for a stored game, and
//! the small choices of the Home (library mode, onboarding, dock).
//!
//! `zl-ffi` only turns these types into UniFFI records; Kotlin keeps the screens, the `Intent`
//! and the permissions. Errors are codes ([`CoreError`]), never sentences.
#![warn(
    missing_docs,
    clippy::missing_docs_in_private_items,
    clippy::too_many_lines,
    clippy::cognitive_complexity
)]

mod achievements;
mod achievements_match;
mod activity;
mod app_folders;
mod app_games;
mod appearance_types;
mod art_choice;
mod art_files;
mod backup;
mod captures;
mod client_library;
mod collections;
mod controllers;
mod default_sounds;
mod detect;
mod emulator_updates;
mod error;
mod esde_import;
mod fill;
mod gametdb_meta;
mod grid_zoom;
mod hashing;
mod hltb;
mod home_folders;
mod home_widgets;
mod jingles;
mod launch;
mod launch_screens;
mod library;
mod libretro;
mod media;
mod meta;
mod meta_config;
mod meta_progress;
mod missing;
mod music;
mod native_ports;
mod orchestrator;
mod overlay;
mod pc_games;
mod perf;
mod perf_types;
mod platform_root;
mod platform_settings;
mod pods;
mod prefs;
mod remap;
mod saves;
mod saves_active;
mod saves_folder;
mod saves_games;
mod saves_ops;
mod saves_types;
mod scrape;
mod screenscraper;
mod screenscraper_game;
pub mod search;
mod secrets;
mod sessions;
mod smart_folders;
mod sort_order;
mod steam_details;
mod steam_friends;
mod steam_library;
mod switch_eu;
mod switch_meta;
mod theme_export;
mod theme_files;
mod theme_parts;
mod theme_resolve;
mod theme_select;
mod theme_store;
mod thumbnails_meta;
mod today;
mod types;
mod unmatched;
mod user_settings;
mod user_wallpaper;

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use zl_config::app::DATABASE_FILE_NAME;
use zl_db::Db;
use zl_platforms::PlatformDb;

pub use achievements::{AchievementsProblem, AchievementsView, NewUnlock, RaAccount};
pub use activity::GameActivity;
pub use appearance_types::{
    argb, AnimationSpeed, ButtonGlyphs, CocoonDataDir, ExternalDisplayDocking, FolderArt,
    FolderSlot, HeroTransition, ImportReport, InstalledPack, InstalledTheme, LaunchScreen,
    LayerChoice, LogoAnimation, MusicSetup, OverlayArt, PackRef, ResolvedTheme, ScheduleTrack,
    ScreenMode, SingleRowStyle, SoundEntry, ThemeColors, ThemeIssue, ThemeSelection, UserSettings,
    Wallpaper, WallpaperKind,
};
pub use art_choice::ArtChoice;
pub use backup::{
    backup_file_name, backup_is_due, backups_to_delete, list_backups, BackupGroup, BackupInfo,
    BackupKind, BackupName, BackupPhase, BackupPlan, BackupProgress, BackupRestoreReport,
    BackupSummary, BackupUnmapped, BackupUnmappedKind, RestorePlan,
};
pub use captures::{Capture, CaptureKind, CaptureScan};
pub use client_library::{ClientImport, ClientImportProblem};
pub use controllers::{glyph_family, GlyphFamily};
pub use emulator_updates::ApkFailure;
pub use error::CoreError;
pub use grid_zoom::{arrange, clamp_level, grid_columns, level_for_pinch, step_level, GridColumns};
pub use hashing::{HashEvent, HashObserver, HashReport, HashRun, HashStatus, RomHash};
pub use home_folders::home_folder_kinds;
pub use home_widgets::HomeWidget;
pub use jingles::{JingleSource, JingleTarget};
pub use launch_screens::LaunchScreenChoice;
pub use libretro::LibretroReport;
pub use media::{GameMedia, MediaCount, MediaImportReport, MediaItem, MediaSources};
pub use music::music_queue;
pub use orchestrator::{MetaReport, MetaTrigger, SourceReport, SourceStatus};
pub use overlay::OverlayChoice;
pub use pc_games::{
    examine_folder, title_of_folder, FolderExam, Machine, PcAddOutcome, PcClient, PcError,
    PcExecutable, PcGameRequest, PcPlacement, PeInfo,
};
pub use perf::{
    perf_clamp_interval_ms, perf_clamp_level, perf_default_interval_ms, perf_default_level,
    perf_interval_choices, perf_level_choices, perf_pick_layer, perf_sampler_plan,
};
pub use perf_types::{
    PerfComparison, PerfFrameDelta, PerfLive, PerfPush, PerfRecentFrames, PerfRunInfo,
    PerfSamplerPlan, PerfSeries, PerfStart, PerfValue,
};
pub use platform_root::PlatformRoot;
pub use pods::{pod_permissions, IndexEntryView, IndexStoreView, InstalledPodView, PodPreview};
pub use remap::{PadButton, Remap};
pub use saves_types::{
    GameSaves, RestoreReport, SaveCard, SaveEmulator, SaveFileView, SaveFolder, SaveLibrary,
    SaveScope, SaveVersion, ScopeOutcome, ScopeRef,
};
pub use scrape::{
    ImageScrapeReport, KeyCheck, ScrapeProgress, ScrapeStop, ScrapeTarget, SourceState,
};
pub use screenscraper::{AccountCheck, ScreenScraperReport, ScreenScraperState, ScreenScraperStop};
pub use search::FuzzySearch;
pub use secrets::{MemorySecrets, SecretStore};
pub use sessions::{PendingSession, SessionEnd};
pub use steam_friends::SteamFriends;
pub use steam_library::{SteamAccount, SteamImport, SteamProblem};
pub use theme_parts::{PartChoice, SmartFolderPart};
pub use today::{TodayPlay, TodaySession};
pub use types::{
    Candidate, CollectionInfo, Detection, FolderKind, GameDetails, GameEntry, InstalledApp,
    InstalledView, LibraryMode, NativePort, Plan, PlatformEmulatorSetting, PlatformEntry,
    ProposedDefault, RootInfo, ScraperConfig, SortOrder,
};
pub use unmatched::UnmatchedGame;
pub use user_wallpaper::WallpaperDisplay;
pub use zl_backup::{Observe as BackupObserve, Observer as BackupObserver};
pub use zl_emulators::{
    ApkError, EmulatorUpdate, InstalledPackage, LatestRelease, Mode as UpdateMode,
    Problem as UpdateProblem, UpdateState,
};
pub use zl_perf::{
    Delta as PerfDelta, FrameStat as PerfFrameStat, FrameStats as PerfFrameStats,
    GraphPoint as PerfGraphPoint, Metric as PerfMetric, MetricDelta as PerfMetricDelta,
    MetricStats as PerfMetricStats, RawReading as PerfReading, RunStats as PerfStats,
    ZoneText as PerfZone,
};
pub use zl_saves::{AccessError, AccessState, Entry, FileAccess, ShizukuState};

/// The service: an open library database and the platform data, shared by every call.
pub struct Service {
    /// Where the database file lives (a scan opens its own connection to it).
    db_path: PathBuf,
    /// The connection for reads and small writes.
    db: Mutex<Db>,
    /// Platforms, emulators and profiles (embedded copy, or a newer one found in the data folder).
    platforms: PlatformDb,
    /// The app data folder: database, `themes/`, `assets/` and the user's own art.
    data_dir: PathBuf,
    /// The files of the selected theme, loaded on first use and dropped when the selection or
    /// the installed themes change.
    theme_cache: Mutex<Option<Arc<theme_files::ThemeFiles>>>,
    /// Where the API keys are kept (in memory until the app sets its own store).
    secrets: Mutex<Arc<dyn secrets::SecretStore>>,
    /// The background hashing of the library's files: its flags, progress and last report.
    hashing: Arc<hashing::HashShared>,
    /// What the app told the core about ScreenScraper: the build's credentials and the language.
    screenscraper: Mutex<screenscraper::Setup>,
    /// The saves vault: the access the app registered, the blob store and the operation lock.
    saves: saves::Runtime,
    /// The recordings and live views of the Performance Pod in progress.
    perf: perf::Runtime,
    /// Held while a backup or a restore runs, so two never overlap.
    backup: Mutex<()>,
}

impl Service {
    /// Opens the service with its data in `data_dir` (created if needed). A newer platform or
    /// emulator list in that folder wins over the embedded one when it is valid; a broken one
    /// is ignored and the embedded copy is used.
    pub fn open(data_dir: &Path) -> Result<Service, CoreError> {
        std::fs::create_dir_all(data_dir).map_err(|_| CoreError::Database)?;
        let db_path = data_dir.join(DATABASE_FILE_NAME);
        let db = Db::open(&db_path)?;
        let platforms = match PlatformDb::load_with_updates(data_dir) {
            Ok(updated) => updated,
            Err(_) => PlatformDb::embedded()?,
        };
        Ok(Service {
            db_path,
            db: Mutex::new(db),
            platforms,
            data_dir: data_dir.to_path_buf(),
            theme_cache: Mutex::new(None),
            secrets: Mutex::new(Arc::new(secrets::MemorySecrets::default())),
            hashing: Arc::default(),
            screenscraper: Mutex::default(),
            saves: saves::Runtime::default(),
            perf: perf::Runtime::default(),
            backup: Mutex::new(()),
        })
    }

    /// Locks the shared connection (a panic in another call does not make the data unusable).
    fn db(&self) -> MutexGuard<'_, Db> {
        self.db.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The platform and emulator data in use.
    pub fn platform_db(&self) -> &PlatformDb {
        &self.platforms
    }
}
