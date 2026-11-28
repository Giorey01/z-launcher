//! The views of the saves vault the apps show (RF-33, RF-60): plain records with stable codes.

/// A version of a scope.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SaveVersion {
    /// Id of the snapshot.
    pub id: i64,
    /// When it was taken, Unix seconds.
    pub created_at: i64,
    /// `manual`, `session_end`, `before_restore` or `import`.
    pub reason: String,
    /// The user's label.
    pub label: Option<String>,
    /// Pinned by the user.
    pub pinned: bool,
    /// Total bytes.
    pub size: u64,
    /// Number of files.
    pub file_count: u32,
}

/// A file a scope holds now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SaveFileView {
    /// Path relative to the folder of the location.
    pub path: String,
    /// Size in bytes.
    pub size: u64,
    /// Modification time, Unix milliseconds.
    pub mtime_ms: i64,
}

/// What names a scope: the location of an emulator, for one game or shared.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScopeRef {
    /// Emulator id.
    pub emulator: String,
    /// Location id.
    pub location: String,
    /// The game, for a per-game location.
    pub game_id: Option<i64>,
}

/// A scope with what it holds now and its versions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SaveScope {
    /// Its identity.
    pub scope: ScopeRef,
    /// Name of the emulator.
    pub emulator_name: String,
    /// Label of the location (English).
    pub label: String,
    /// `per_game` or `shared`.
    pub kind: String,
    /// The console it is listed under.
    pub platform: String,
    /// Title of the game, for a per-game scope.
    pub game_title: Option<String>,
    /// The files it holds now (empty when none, or when it is not reachable).
    pub files: Vec<SaveFileView>,
    /// Bytes of those files.
    pub bytes: u64,
    /// Its versions, newest first.
    pub versions: Vec<SaveVersion>,
    /// Why the scope could not be read (a code), when it could not.
    pub problem: Option<String>,
    /// The scope's emulator cannot be reached: the reach code.
    pub unreachable: Option<String>,
}

/// An installed emulator that has save data.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SaveEmulator {
    /// Emulator id.
    pub id: String,
    /// Display name.
    pub name: String,
    /// Reach code (`READY`, `NEEDS_ALL_FILES`, ...).
    pub reach: String,
    /// The base folder, when there is one.
    pub base: Option<String>,
    /// The user chose the folder.
    pub user_folder: bool,
    /// A device confirmed the data.
    pub verified: bool,
    /// The database's note.
    pub note: Option<String>,
}

/// The saves of one game.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GameSaves {
    /// The emulators installed that have save data.
    pub emulators: Vec<SaveEmulator>,
    /// The scopes that concern the game.
    pub scopes: Vec<SaveScope>,
}

/// The scopes of one console in the vault.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VaultConsole {
    /// Platform id.
    pub platform: String,
    /// Its scopes.
    pub scopes: Vec<SaveScope>,
}

/// The vault: every console with versions or shared scopes, and the state of the emulators.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Vault {
    /// The emulators installed that have save data.
    pub emulators: Vec<SaveEmulator>,
    /// The consoles.
    pub consoles: Vec<VaultConsole>,
}

/// The result of a snapshot for one scope.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScopeOutcome {
    /// The scope.
    pub scope: ScopeRef,
    /// `CREATED`, `UNCHANGED`, `EMPTY`, `UNREACHABLE`, `TOO_LARGE` or `FAILED`.
    pub status: String,
    /// The reach code for `UNREACHABLE`, the error code for `FAILED`.
    pub detail: Option<String>,
    /// The new snapshot, for `CREATED`.
    pub snapshot_id: Option<i64>,
}

/// The result of a restore.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RestoreReport {
    /// The safety copy of the state before the restore, when there was something to copy.
    pub safety_snapshot: Option<i64>,
    /// Files written.
    pub written: u32,
}
