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
