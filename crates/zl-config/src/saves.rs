//! Tunables of the saves vault (RF-57..60, RF-81): how far the search for save files goes, how
//! many versions are kept and how big an import may be. Defined in `docs/spec/saves.md`.

/// Levels of folders searched under the `dir` of a save location. A memory card folder is flat
/// and a Switch save is a few levels deep; this stops a loop of links or a stray huge tree.
pub const MAX_WALK_DEPTH: usize = 12;

/// Levels of folders searched, from the shared storage and from each ROM folder, for the folder
/// of an emulator the user moved. User folders sit near the top (`Games/<console>/<emulator>` is
/// three levels down).
pub const DISCOVERY_DEPTH: usize = 4;

/// Folders one such search reads at most, so a storage with a huge tree cannot stall it.
pub const DISCOVERY_MAX_FOLDERS: usize = 4000;

/// Files one scope may hold. A scope over this is not versioned (`TOO_LARGE`): it is not a save
/// folder any more.
pub const MAX_SCOPE_FILES: usize = 5000;

/// Bytes one scope may hold for an automatic snapshot (1 GiB). Past it the user must ask for the
/// snapshot, so a session end never copies a huge folder by surprise.
pub const MAX_AUTO_SCOPE_BYTES: u64 = 1024 * 1024 * 1024;

/// Bytes read or written at a time (256 KiB): small enough to cross the Kotlin boundary without
/// pressure, large enough that hashing a memory card takes a moment.
pub const READ_CHUNK_BYTES: usize = 256 * 1024;

/// Automatic snapshots (game ended) kept per scope, not counting the pinned ones. Ten sessions
/// are enough to find the one before a bad save without filling the storage.
pub const KEEP_SESSION_END: usize = 10;

/// Safety copies made before a restore kept per scope, not counting the pinned ones.
pub const KEEP_BEFORE_RESTORE: usize = 5;

/// Manual and imported snapshots kept per scope, not counting the pinned ones: the user made them
/// on purpose, so the limit is high and only stops a runaway.
pub const KEEP_MANUAL: usize = 50;

/// Versions the Saves Pod lists for a game before the user asks for all of them: the latest
/// ones are what one goes back to; the others are kept (see the limits above).
pub const SHOWN_VERSIONS: u32 = 3;

/// Longest label a snapshot takes, in characters.
pub const MAX_LABEL_CHARS: usize = 60;

/// Files an imported ZIP may declare.
pub const MAX_IMPORT_FILES: usize = 20_000;

/// Bytes an imported ZIP may expand to (2 GiB), checked on what is really read.
pub const MAX_IMPORT_BYTES: u64 = 2 * 1024 * 1024 * 1024;

/// Bytes the manifest of an imported ZIP may have.
pub const MAX_IMPORT_MANIFEST_BYTES: u64 = 8 * 1024 * 1024;

/// Folder of the shared storage where exports go, relative to its root.
pub const EXPORT_DIR: &str = "Download/ZLauncher/saves";

/// Folder of the app data that holds the blobs of the vault.
pub const STORE_DIR: &str = "saves";

/// Setting key: whether a snapshot is taken when a game ends (`1`, the default, or `0`).
pub const SETTING_AUTO_SNAPSHOT: &str = "saves.auto_snapshot";

/// The root of the shared storage the core assumes until the app tells it the real one.
pub const DEFAULT_STORAGE_ROOT: &str = "/storage/emulated/0";
