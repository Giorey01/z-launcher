//! PC games from an exe (`docs/spec/pc-games.md`): what counts as an installer, which settings
//! keys hold the user's choices, and the buffer sizes of the copy.

/// File name prefixes (compared on the lower-cased name without `.exe`) of executables that are
/// not the game: installers, uninstallers, redistributable setups and crash reporters. The first
/// four are the ones the spec names; the others are what portable game folders commonly carry
/// next to the real exe, and each one would otherwise make the folder "ambiguous" for no reason.
pub const NON_GAME_EXE_PREFIXES: &[&str] = &[
    "unins",
    "setup",
    "vc_redist",
    "dxsetup",
    "vcredist",
    "dotnetfx",
    "oalinst",
    "unitycrashhandler",
    "crashreporter",
    "crashhandler",
];

/// Extension (lower case, no dot) of the executables the examination lists.
pub const EXE_EXTENSION: &str = "exe";

/// Folder of the games folder that receives the game files of Windows games (Cocoon's name).
pub const WINDOWS_FOLDER: &str = "windows";

/// Extension of the game file of a PC game, the same file Cocoon and ES-DE read for `windows/`.
pub const GAME_FILE_EXTENSION: &str = "localgameid";

/// Settings key of the client used for non-Steam games when none is chosen per game.
pub const KEY_DEFAULT_CLIENT: &str = "pc.default_client";

/// Prefix of the settings keys of the games storage folder of each client
/// (`pc.storage.droiddeck`): the folder the client scans for games.
pub const KEY_STORAGE_PREFIX: &str = "pc.storage.";

/// Settings key of the "copy instead of move" option (`1` when on, absent or `0` when off).
pub const KEY_COPY_INSTEAD_OF_MOVE: &str = "pc.copy_instead_of_move";

/// Size of the buffers used to copy and compare files while a game folder is moved (bytes).
/// 1 MiB keeps the number of reads small on a microSD card without holding much memory.
pub const COPY_BUFFER_BYTES: usize = 1 << 20;

/// Name of the probe folder created (and removed at once) in a client's games storage folder to
/// know whether it is writable before anything is moved.
pub const WRITE_PROBE_NAME: &str = ".zl-write-probe";

/// Prefix of the settings keys of the default container of each client that needs one
/// (`pc.container.winnative`): the container id the games of that client run in when the game
/// has none of its own.
pub const KEY_CONTAINER_PREFIX: &str = "pc.container.";

/// Folder, relative to the Android root of the first drive of a client (its public Download
/// folder), where the `.desktop` shortcuts of the `desktop_shortcut` strategy are written. A public
/// folder: the client reads the shortcut from any path it is given as long as it has all-files
/// access, so no private folder of the client is touched.
pub const SHORTCUTS_SUBDIR: &str = "Z-Launcher/shortcuts";

/// Extension (no dot) of the shortcut files.
pub const SHORTCUT_EXTENSION: &str = "desktop";

/// How many backslashes stand for one in the `Exec` line of a shortcut: the client unescapes the
/// line twice, so a path separator is written as four backslashes (with one or two the path
/// reaches Wine without separators).
pub const SHORTCUT_BACKSLASHES: usize = 4;

/// Prefixes under which the primary shared storage is also reachable, and what they stand for.
/// A game folder picked by a file browser may carry any of them; the drive maps are written for
/// the canonical form (the second element).
pub const ANDROID_PATH_ALIASES: &[(&str, &str)] = &[
    ("/sdcard", "/storage/emulated/0"),
    ("/storage/self/primary", "/storage/emulated/0"),
];

/// Where a volume usually keeps the games GameNative scans, relative to the volume's root
/// (`<volume>/GameNative/CustomGames`): the suggestion shown next to the storage folder setting
/// of the clients that take games as folders with an id. The user may pick any folder the client
/// scans; nothing is created or assumed from this.
pub const GAMENATIVE_STORAGE_HINT: &str = "GameNative/CustomGames";

/// Longest id of a client (`manual_id` strategy) accepted when the user types or pastes it, in
/// characters. The ids seen are numbers or UUIDs (36); this only stops absurd text from ending
/// up in the game file.
pub const MAX_CLIENT_ID_CHARS: usize = 128;
