//! Plain data the service hands to the apps.

use zl_db::GameKind;
use zl_platforms::{LaunchIntent, ProfileRef, ResolvedBy};

/// A ROM folder the user added.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RootInfo {
    /// Row id.
    pub id: i64,
    /// Absolute path of the folder.
    pub path: String,
    /// SAF tree URI the user granted for the folder, if any.
    pub saf_tree: Option<String>,
    /// Whether scans include the folder.
    pub enabled: bool,
}

/// What a folder of the Home is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FolderKind {
    /// One platform, or a group of platforms ("PC"); its name comes with it.
    Platform,
    /// The favourite games.
    Favorites,
    /// The games played last, newest first.
    Recent,
    /// The games never played.
    NeverPlayed,
    /// The games with the most play time, longest first.
    MostPlayed,
    /// The games added to the library recently.
    New,
    /// Installed Android apps that are not games and not emulators.
    Apps,
    /// Installed emulators.
    Emulators,
    /// A manual folder the user made (`@folder:<id>`); its name comes with it.
    Collection,
    /// The hidden games.
    Hidden,
}

/// A folder of the Home: a platform present in the library, or a Smart Folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlatformEntry {
    /// Canonical platform id, group folder id, or Smart Folder id (`@favorites`, ...).
    pub id: String,
    /// English display name of a platform; the apps name the Smart Folders by `kind`.
    pub name: String,
    /// Games that are not missing (nor hidden, outside the Hidden folder).
    pub games: u32,
    /// What the folder is.
    pub kind: FolderKind,
}

/// An installed launcher app, as the app reports it, for the Apps and Emulators folders.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstalledApp {
    /// Android package name.
    pub package: String,
    /// The app declares itself a game.
    pub is_game: bool,
}

/// How a list of games is ordered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortOrder {
    /// By title, A to Z.
    Name,
    /// Last played first; never played last.
    LastPlayed,
    /// Most play time first.
    PlayTime,
    /// Added to the library last first.
    Added,
    /// Best rated first; unrated last.
    Rating,
    /// The user's own order (manual folders only).
    Manual,
}

/// A manual folder with the games it holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CollectionInfo {
    /// Row id.
    pub id: i64,
    /// Folder id as the Home uses it (`@folder:<id>`).
    pub folder_id: String,
    /// The name the user gave.
    pub name: String,
    /// Games in it that are not missing.
    pub games: u32,
}

/// A game as listed on screen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GameEntry {
    /// Row id.
    pub id: i64,
    /// Display title.
    pub title: String,
    /// Canonical platform id.
    pub platform_id: String,
    /// English platform name.
    pub platform_name: String,
    /// Shape of the entry.
    pub kind: GameKind,
    /// Not found by the last scan.
    pub missing: bool,
    /// The title to show: `title` without the tags of the file name (`(Europe)`, `[v0]`).
    pub display_title: String,
    /// Best cover, if the game has media.
    pub icon: Option<String>,
    /// Best hero image.
    pub hero: Option<String>,
    /// Best logo.
    pub logo: Option<String>,
    /// For an Android app filed under a console (a recomp or port), its package.
    pub app_package: Option<String>,
    /// Marked as a favourite.
    pub favorite: bool,
    /// Native versions of the game (Android apps filed under its console that are the same
    /// game): another way to start it.
    pub ports: Vec<NativePort>,
}

/// A platform of the library with its default emulator, for the settings screen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlatformEmulatorSetting {
    /// Canonical platform id.
    pub platform_id: String,
    /// English platform name.
    pub platform_name: String,
    /// The default set for the platform, if any (it may not be installed any more).
    pub current: Option<Candidate>,
    /// Emulators installed on the device that can launch the platform, preferred first.
    pub candidates: Vec<Candidate>,
}

/// An emulator choice shown to the user, with the names the screen needs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate {
    /// What to save when the user picks it.
    pub profile: ProfileRef,
    /// Emulator display name.
    pub emulator_name: String,
    /// RetroArch core display name.
    pub core_name: Option<String>,
    /// The name of the profile when it is not just the emulator's (two ways to launch with the
    /// same app, such as "GameHub Lite" and "GameHub Lite Local"); `None` otherwise.
    pub variant: Option<String>,
}

/// What to do to launch a game.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Plan {
    /// Start this intent.
    Launch {
        /// The intent.
        intent: Box<LaunchIntent>,
        /// The profile it comes from.
        profile: ProfileRef,
        /// The step that chose it.
        by: ResolvedBy,
    },
    /// The user must pick; empty means no installed emulator can launch the game.
    NeedsChoice {
        /// Installed choices, preferred first.
        candidates: Vec<Candidate>,
    },
    /// The game has native versions and the user has not said yet how to start it: with the
    /// emulator or with one of them (the answer goes to `Service::set_game_runner`).
    ChooseRunner {
        /// The native versions.
        ports: Vec<NativePort>,
    },
}

/// An emulator found on the device.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstalledView {
    /// Emulator id.
    pub emulator: String,
    /// Display name.
    pub name: String,
    /// Installed packages of it.
    pub packages: Vec<String>,
}

/// A native version of a game: an Android app (a recompilation or a port) filed under the same
/// console.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NativePort {
    /// The app's own entry (hidden from the grid), whose launch starts the app.
    pub game_id: i64,
    /// The app's package.
    pub package: String,
    /// The app's title as filed.
    pub title: String,
}

/// The default proposed for one platform of the library.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProposedDefault {
    /// Canonical platform id.
    pub platform_id: String,
    /// English platform name.
    pub platform_name: String,
    /// The proposed emulator.
    pub candidate: Candidate,
}

/// Result of detecting emulators.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Detection {
    /// Emulators present, in database order.
    pub installed: Vec<InstalledView>,
    /// Proposed default for each platform of the library an installed emulator launches.
    pub proposed: Vec<ProposedDefault>,
}

/// How the Home shows the library.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LibraryMode {
    /// One folder per platform.
    Smart,
    /// All games on the Home.
    Simple,
}

/// Comprehensive details of a game, including metadata and media.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct GameDetails {
    /// Row id.
    pub id: i64,
    /// Canonical platform id.
    pub platform_id: String,
    /// English platform name.
    pub platform_name: String,
    /// Original file title.
    pub title: String,
    /// Path of the primary file (or folder) of the game.
    pub path: String,
    /// Clean display title (with user override applied if set).
    pub display_title: String,
    /// Synopsis or description.
    pub description: Option<String>,
    /// Release date (YYYY-MM-DD or YYYY).
    pub release_date: Option<String>,
    /// Developer studio.
    pub developer: Option<String>,
    /// Publisher company.
    pub publisher: Option<String>,
    /// Comma-separated genres.
    pub genres: Option<String>,
    /// Maximum player count.
    pub players: Option<u32>,
    /// Rating normalized to 0.0 - 5.0.
    pub rating: Option<f32>,
    /// Best cover art path.
    pub icon: Option<String>,
    /// Best hero wallpaper path.
    pub hero: Option<String>,
    /// Best logo path.
    pub logo: Option<String>,
    /// Screenshot file paths.
    pub screenshots: Vec<String>,
    /// Video preview path.
    pub video: Option<String>,
    /// The title is the user's (an override that scraping never replaces).
    pub title_custom: bool,
    /// The description is the user's (an override that scraping never replaces).
    pub description_custom: bool,
}

/// Configuration of the metadata orchestrator.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScraperConfig {
    /// Priority order of the sources: the first one that has a field fills it.
    pub sources_order: Vec<zl_db::ScraperSource>,
    /// Sources the user switched off.
    pub disabled_sources: Vec<zl_db::ScraperSource>,
    /// Mode of the runs the user starts ("Run now").
    pub mode: zl_db::ScrapeMode,
    /// The fields of the `ChosenFields` mode.
    pub chosen_fields: Vec<zl_meta::Field>,
    /// Download only on an unmetered connection (default on).
    pub wifi_only: bool,
    /// SteamGridDB API key.
    pub steamgriddb_key: Option<String>,
}
