//! Serde types of the two data files, exactly as `docs/spec/platforms.md` describes them.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// A file with an extension that stands in for a game and carries a tag (Steam app id, ...).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TagFileRule {
    /// Extension of the tag file, lowercase, without the dot.
    pub ext: String,
    /// Key of the tag the file carries (`steamappid`, `scummvm_id`, ...).
    pub key: String,
}

/// One platform, identified by the Cocoon folder name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Platform {
    /// Folder name and id of the platform (`psx`, `snes`, ...).
    pub id: String,
    /// Display name, in English; the apps may translate it.
    pub name: String,
    /// Year the platform first came out (in its first market), shown under its name on the
    /// top screen; absent for engines, runtimes and collections that have none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub released: Option<u16>,
    /// Extensions of the game files, lowercase, without the dot; multi-part ones like `p8.png`.
    pub extensions: Vec<String>,
    /// Other names this platform goes by (ES-DE ids such as `sfc`), accepted wherever an id is.
    #[serde(default)]
    pub aliases: Vec<String>,
    /// Games of this platform come as several discs bundled by an `.m3u` list.
    #[serde(default)]
    pub multi_disc: bool,
    /// The games of this platform use both screens of a dual-screen handheld (DS, 3DS, Wii U
    /// GamePad), so the second display is not free for the overlay dashboard.
    #[serde(default)]
    pub uses_both_screens: bool,
    /// Whether the id is one of Cocoon's folder names (otherwise it is an extra of ours).
    #[serde(default)]
    pub cocoon: bool,
    /// Tag files that represent games of this platform.
    #[serde(default)]
    pub tag_files: Vec<TagFileRule>,
}

/// An Android package that provides an emulator, with the activity to start.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Package {
    /// Android package name.
    pub package: String,
    /// Full class name of the activity to start; absent means "the app's launcher activity".
    #[serde(default)]
    pub activity: Option<String>,
    /// Whether a source confirms this package/activity pair.
    pub verified: bool,
}

/// How an emulator is built, which decides how its cores and profiles work.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EmulatorKind {
    /// A single emulator app.
    Standalone,
    /// RetroArch: one app, many cores chosen per platform.
    Retroarch,
}

/// The form in which a profile needs the ROM to be handed over.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RomAccess {
    /// A raw filesystem path (`{rom}`).
    Path,
    /// A `file://` URI (`{rom_uri}`).
    FileUri,
    /// A `content://` URI served by the launcher's FileProvider (`{rom_provider}`).
    ContentUri,
    /// A Storage Access Framework document URI (`{rom_saf}`).
    Saf,
    /// No ROM at all: the launch is driven by tags.
    None,
}

/// An integer extra: a literal number or a template that must render to one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum IntTemplate {
    /// A fixed number.
    Literal(i64),
    /// Text with variables, parsed as an integer after substitution.
    Template(String),
}

/// The typed value of an extra, still with variables to substitute.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ExtraTemplateValue {
    /// A string extra.
    String {
        /// Template of the string.
        value: String,
    },
    /// A boolean extra.
    Bool {
        /// The flag.
        value: bool,
    },
    /// An integer extra.
    Int {
        /// The number or its template.
        value: IntTemplate,
    },
    /// A string array extra.
    StringArray {
        /// Template of each element.
        value: Vec<String>,
    },
}

/// One extra of an intent template.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExtraTemplate {
    /// Name of the extra.
    pub key: String,
    /// The extra is left out (instead of failing the launch) when a variable of its value is
    /// missing, like `optional` of a URI grant.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub optional: bool,
    /// Its typed value.
    #[serde(flatten)]
    pub value: ExtraTemplateValue,
}

/// ClipData attached to the intent, so the target may read the URI.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClipTemplate {
    /// URI template.
    pub uri: String,
    /// MIME type of the clip item.
    pub mime: String,
}

/// A URI the launcher must grant to the target package before starting it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GrantTemplate {
    /// URI template.
    pub uri: String,
    /// Grant read access.
    pub read: bool,
    /// Grant write access.
    pub write: bool,
    /// Skip the grant (instead of failing) when the caller has no value for the variable.
    #[serde(default)]
    pub optional: bool,
    /// Grant every URI below this one too (`FLAG_GRANT_PREFIX_URI_PERMISSION`): a tree URI
    /// granted this way lets the target list the tree's folders and open files by name.
    #[serde(default)]
    pub prefix: bool,
}

/// Android intent of a profile, with `{variables}` in the strings.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct IntentTemplate {
    /// Intent action; absent means none.
    #[serde(default)]
    pub action: Option<String>,
    /// Intent categories.
    #[serde(default)]
    pub category: Vec<String>,
    /// Data URI template.
    #[serde(default)]
    pub data: Option<String>,
    /// MIME type.
    #[serde(default)]
    pub mime: Option<String>,
    /// Extras, in order.
    #[serde(default)]
    pub extras: Vec<ExtraTemplate>,
    /// Flags by name (see `KNOWN_FLAGS` in the spec).
    #[serde(default)]
    pub flags: Vec<String>,
    /// ClipData to attach.
    #[serde(default)]
    pub clip_data: Option<ClipTemplate>,
    /// URI permissions to grant to the target package before the launch.
    #[serde(default)]
    pub uri_grants: Vec<GrantTemplate>,
}

/// One way to launch games of some platforms with an emulator.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Profile {
    /// Id of the profile, unique inside its emulator.
    pub id: String,
    /// Label shown to the user, in English.
    pub label: String,
    /// Platforms this profile launches.
    pub platforms: Vec<String>,
    /// How the ROM must be handed over.
    pub rom_access: RomAccess,
    /// The profile needs a RetroArch core (`{core}`, `{core_path}`).
    #[serde(default)]
    pub uses_core: bool,
    /// The intent to build.
    pub intent: IntentTemplate,
    /// The profile only works for a PC game whose `pc_client` tag names its emulator (it needs
    /// the tags the PC games pipeline writes): it is never offered as a candidate for the
    /// platform, so it does not turn a single installed client into a choice.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub pc_client_only: bool,
    /// Whether a source confirms the intent.
    pub verified: bool,
    /// Where the intent comes from (`es-de`, `es-de+device`, `upstream`, `manual`).
    pub source: String,
    /// Date a real device launched a game with this intent, when one did.
    #[serde(default)]
    pub verified_on: Option<String>,
    /// Free note on differences from the source or open questions.
    #[serde(default)]
    pub note: Option<String>,
}

/// A RetroArch core for one platform.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Core {
    /// Id of the core, stable across builds (`mednafen_psx`).
    pub id: String,
    /// Display name.
    pub name: String,
    /// File name of the shared library inside RetroArch's core folder.
    pub file: String,
}

/// How the launcher gets a PC game folder into a client (`pc_import`, `docs/spec/pc-games.md`).
/// Only strategies the core implements are listed; a new one is added together with its code.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PcStrategy {
    /// The client scans a games storage folder: the game folder must be an immediate
    /// sub-folder of it, and the client gives the game an id we cannot know.
    ScannedFolder,
    /// Nothing is registered: the client starts an exe given by its Windows path inside a
    /// container the user chose. The folder must lie under one of the client's drives.
    BootExe,
    /// The launcher writes a `.desktop` shortcut in a public folder and the client starts that
    /// file inside a container the user chose. The folder must lie under one of the drives.
    DesktopShortcut,
    /// Like `ScannedFolder`, but the client reads the game's id from a hidden file in the game
    /// folder (`.gamenative`), so we choose it and write it.
    ScannedFolderWithId,
    /// Nothing can be registered from outside: the user adds the game in the client and tells us
    /// the id the client gave it.
    ManualId,
}

impl PcStrategy {
    /// Stable snake_case name, as written in the data and handed to the apps.
    pub fn as_str(self) -> &'static str {
        match self {
            PcStrategy::ScannedFolder => "scanned_folder",
            PcStrategy::BootExe => "boot_exe",
            PcStrategy::DesktopShortcut => "desktop_shortcut",
            PcStrategy::ScannedFolderWithId => "scanned_folder_with_id",
            PcStrategy::ManualId => "manual_id",
        }
    }

    /// Whether the client scans a games storage folder the game folder must sit in.
    pub fn uses_storage_folder(self) -> bool {
        matches!(
            self,
            PcStrategy::ScannedFolder | PcStrategy::ScannedFolderWithId
        )
    }

    /// Whether the game has an id of the client, written as the `localgameid` line of the game
    /// file.
    pub fn has_client_id(self) -> bool {
        matches!(self, PcStrategy::ScannedFolderWithId | PcStrategy::ManualId)
    }

    /// Whether the client runs the game in a container the user chose.
    pub fn needs_container(self) -> bool {
        matches!(self, PcStrategy::BootExe | PcStrategy::DesktopShortcut)
    }

    /// Whether the client sees the game through drive letters (`PcImport::drives`).
    pub fn uses_drives(self) -> bool {
        self.needs_container()
    }
}

/// A drive letter of a client's Wine container and the Android folder it shows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PcDrive {
    /// Upper case letter (`D`), without the colon.
    pub letter: String,
    /// Absolute Android path of the folder, no trailing slash (`/storage/emulated/0/Download`).
    pub root: String,
}

/// The `pc_import` field of an emulator: it is a client that can run PC games from an exe.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PcImport {
    /// How a game folder is registered in the client.
    pub strategy: PcStrategy,
    /// The profile that launches a game of this client by its `pc_client` tag; the first profile
    /// of the emulator that launches the platform when absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub profile: Option<String>,
    /// The drives of the client's containers, for the strategies that use drives: the folders a
    /// game can live in. The Windows path of an exe is computed from them at launch.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub drives: Vec<PcDrive>,
    /// Where the client keeps its games storage by default on a volume, relative to the volume's
    /// root (`Android/data/com.droiddeck.launcher/files/steam`), for the strategies that use a
    /// storage folder: the app offers it for each removable volume. Inside `Android/data` the
    /// folder can only be written through Shizuku (`docs/spec/pc-games.md` §3.6).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_storage: Option<String>,
    /// Where the client keeps the Steam games it installs on a volume, relative to the volume's
    /// root (`Android/data/com.droiddeck.launcher/files/steam/steamapps`): the folder of Steam's
    /// `appmanifest_<id>.acf` files. The launcher reads it to bring the games installed in the
    /// client into the library; the client's Steam profile starts them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub steam_library: Option<String>,
}

/// An emulator with its packages, profiles and (for RetroArch) cores.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Emulator {
    /// Id of the emulator.
    pub id: String,
    /// Display name.
    pub name: String,
    /// Standalone app or RetroArch.
    pub kind: EmulatorKind,
    /// Packages that provide it, most common first.
    pub packages: Vec<Package>,
    /// Platforms any profile of this emulator launches.
    pub platforms: Vec<String>,
    /// Launch profiles, preferred first.
    pub profiles: Vec<Profile>,
    /// RetroArch cores by platform id, preferred first.
    #[serde(default)]
    pub cores: BTreeMap<String, Vec<Core>>,
    /// Where it keeps its saves (RF-57); absent when the database does not know.
    #[serde(default)]
    pub saves: Option<crate::saves::SaveData>,
    /// Where its releases are published (RF-12); absent when no official APK is published.
    #[serde(default)]
    pub release: Option<crate::release::ReleaseSource>,
    /// How PC games from an exe are added to it (`docs/spec/pc-games.md`); absent when the
    /// client has no strategy.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pc_import: Option<PcImport>,
}

/// An entry of a preference list: an emulator, and for RetroArch which core.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PrefEntry {
    /// Id of the emulator.
    pub emulator: String,
    /// Id of a core, for RetroArch; absent means the platform's first core.
    #[serde(default)]
    pub core: Option<String>,
}

/// A Home folder that shows the games of several platforms together (Steam and Windows under
/// "PC"). Each game keeps its own platform, so launching and settings do not change.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Folder {
    /// Id of the folder; it must not be the id or alias of a platform.
    pub id: String,
    /// Display name, in English; the apps may translate it.
    pub name: String,
    /// Canonical ids of the member platforms, in the order their folder art is tried.
    pub platforms: Vec<String>,
}

/// Contents of `platforms.json`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlatformsFile {
    /// Format version the file follows.
    pub schema: u32,
    /// Version of the data; the higher copy wins.
    pub version: u32,
    /// The platforms.
    pub platforms: Vec<Platform>,
    /// Folders that group several platforms on the Home.
    #[serde(default)]
    pub folders: Vec<Folder>,
}

/// Contents of `emulators.json`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EmulatorsFile {
    /// Format version the file follows.
    pub schema: u32,
    /// Version of the data; the higher copy wins.
    pub version: u32,
    /// Preference order used for platforms without a list of their own.
    #[serde(default)]
    pub default_preference: Vec<PrefEntry>,
    /// Preference order per platform id.
    #[serde(default)]
    pub preferences: BTreeMap<String, Vec<PrefEntry>>,
    /// The emulators.
    pub emulators: Vec<Emulator>,
}
