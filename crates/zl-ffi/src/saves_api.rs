//! The saves half of the [`Core`] object (RF-33, RF-57..60, RF-81): the file access Kotlin
//! implements (direct or through Shizuku), and the vault's calls. Rules in `docs/spec/saves.md`.

use std::io::Read;
use std::path::Path;
use std::sync::Arc;

use zl_config::saves::READ_CHUNK_BYTES;
use zl_core as core;
use zl_saves as saves;

use crate::core_object::Core;
use crate::error::CoreError;
use crate::types::GameEntry;

/// Result of a core call.
type Res<T> = Result<T, CoreError>;

/// Why a file operation of the app failed.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error, uniffi::Error)]
pub enum SaveFileError {
    /// The path does not exist.
    #[error("not_found")]
    NotFound,
    /// The system refused.
    #[error("denied")]
    Denied,
    /// The service this path needs (Shizuku) is not there.
    #[error("unreachable")]
    Unreachable,
    /// Any other failure.
    #[error("io")]
    Io,
}

impl From<uniffi::UnexpectedUniFFICallbackError> for SaveFileError {
    /// An exception Kotlin did not map is an I/O failure.
    fn from(_: uniffi::UnexpectedUniFFICallbackError) -> Self {
        SaveFileError::Io
    }
}

impl From<SaveFileError> for saves::AccessError {
    /// One to one.
    fn from(e: SaveFileError) -> Self {
        match e {
            SaveFileError::NotFound => saves::AccessError::NotFound,
            SaveFileError::Denied => saves::AccessError::Denied,
            SaveFileError::Unreachable => saves::AccessError::Unreachable,
            SaveFileError::Io => saves::AccessError::Io,
        }
    }
}

mirror_enum! {
    /// What the user gave the launcher about Shizuku.
    ShizukuState <=> saves::ShizukuState { NotInstalled, NotRunning, NoPermission, Ready }
}

mirror_record! {
    /// What the app can reach of the emulators' files.
    SaveAccessState <=> saves::AccessState {
        /// Root of the shared storage.
        plain storage_root: String,
        /// The user gave access to all files.
        plain all_files: bool,
        /// All-files access also opens `Android/data` (Android 10 and earlier).
        plain android_data_direct: bool,
        /// State of Shizuku.
        plain shizuku: ShizukuState,
    }
}

mirror_record! {
    /// A file or folder.
    SaveEntry <=> saves::Entry {
        /// Name without the folder.
        plain name: String,
        /// Whether it is a folder.
        plain is_dir: bool,
        /// Size in bytes.
        plain size: u64,
        /// Modification time, Unix milliseconds.
        plain mtime_ms: i64,
    }
}

/// The files of the emulators, implemented in Kotlin: plain `java.io.File` for shared storage and
/// the Shizuku service for `Android/data`. Paths are absolute with `/`.
#[uniffi::export(with_foreign)]
pub trait SaveFiles: Send + Sync {
    /// What can be reached right now.
    fn state(&self) -> SaveAccessState;
    /// The direct children of a folder.
    fn list(&self, dir: String) -> Result<Vec<SaveEntry>, SaveFileError>;
    /// The entry at a path, `None` when there is none.
    fn stat(&self, path: String) -> Result<Option<SaveEntry>, SaveFileError>;
    /// Up to `max` bytes of the file from `offset`; an empty answer is the end.
    fn read(&self, path: String, offset: u64, max: u32) -> Result<Vec<u8>, SaveFileError>;
    /// Starts writing `path`: a new temporary file next to it, creating the folders.
    fn write_begin(&self, path: String) -> Result<(), SaveFileError>;
    /// Appends bytes to the file begun for `path`.
    fn write_chunk(&self, path: String, bytes: Vec<u8>) -> Result<(), SaveFileError>;
    /// Puts the finished file in place of `path` and sets its time when `mtime_ms` is positive.
    fn write_finish(&self, path: String, mtime_ms: i64) -> Result<(), SaveFileError>;
    /// Drops what `write_begin` made.
    fn write_abort(&self, path: String);
    /// Removes a file (a missing one is not an error).
    fn remove(&self, path: String) -> Result<(), SaveFileError>;
}

/// Adapts the foreign files to the core's trait.
struct Files(Arc<dyn SaveFiles>);

/// A reader that asks Kotlin for the next block each time.
struct Remote {
    /// The files.
    files: Arc<dyn SaveFiles>,
    /// The file.
    path: String,
    /// Bytes read so far.
    offset: u64,
}

impl Read for Remote {
    /// Reads the next block.
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let max = u32::try_from(buf.len().min(READ_CHUNK_BYTES)).unwrap_or(u32::MAX);
        let bytes = self
            .files
            .read(self.path.clone(), self.offset, max)
            .map_err(|_| std::io::Error::other("read"))?;
        let n = bytes.len().min(buf.len());
        buf[..n].copy_from_slice(&bytes[..n]);
        self.offset += n as u64;
        Ok(n)
    }
}

impl saves::FileAccess for Files {
    /// Asks Kotlin.
    fn state(&self) -> saves::AccessState {
        self.0.state().into()
    }
    /// Asks Kotlin.
    fn list(&self, dir: &str) -> Result<Vec<saves::Entry>, saves::AccessError> {
        let entries = self
            .0
            .list(dir.to_string())
            .map_err(saves::AccessError::from)?;
        Ok(entries.into_iter().map(Into::into).collect())
    }
    /// Asks Kotlin.
    fn stat(&self, path: &str) -> Result<Option<saves::Entry>, saves::AccessError> {
        let entry = self
            .0
            .stat(path.to_string())
            .map_err(saves::AccessError::from)?;
        Ok(entry.map(Into::into))
    }
    /// A reader over blocks from Kotlin; the file must exist.
    fn open(&self, path: &str) -> Result<Box<dyn Read + Send>, saves::AccessError> {
        self.0
            .stat(path.to_string())
            .map_err(saves::AccessError::from)?
            .ok_or(saves::AccessError::NotFound)?;
        Ok(Box::new(Remote {
            files: self.0.clone(),
            path: path.to_string(),
            offset: 0,
        }))
    }
    /// Begins, sends the blocks, finishes; aborts on a failure.
    fn write(
        &self,
        path: &str,
        source: &mut dyn Read,
        mtime_ms: i64,
    ) -> Result<u64, saves::AccessError> {
        self.0
            .write_begin(path.to_string())
            .map_err(saves::AccessError::from)?;
        let sent = self.send(path, source);
        match sent {
            Ok(total) => {
                self.0
                    .write_finish(path.to_string(), mtime_ms)
                    .map_err(saves::AccessError::from)?;
                Ok(total)
            }
            Err(e) => {
                self.0.write_abort(path.to_string());
                Err(e)
            }
        }
    }
    /// Asks Kotlin.
    fn remove(&self, path: &str) -> Result<(), saves::AccessError> {
        Ok(self.0.remove(path.to_string())?)
    }
}

impl Files {
    /// Sends the blocks of `source` to the file begun for `path`; the bytes sent.
    fn send(&self, path: &str, source: &mut dyn Read) -> Result<u64, saves::AccessError> {
        let mut buf = vec![0u8; READ_CHUNK_BYTES];
        let mut total = 0u64;
        loop {
            let n = source.read(&mut buf).map_err(|_| saves::AccessError::Io)?;
            if n == 0 {
                return Ok(total);
            }
            self.0.write_chunk(path.to_string(), buf[..n].to_vec())?;
            total += n as u64;
        }
    }
}

mirror_record! {
    /// A version of a scope.
    SaveVersion <=> core::SaveVersion {
        /// Id of the snapshot.
        plain id: i64,
        /// When, Unix seconds.
        plain created_at: i64,
        /// `manual`, `session_end`, `before_restore` or `import`.
        plain reason: String,
        /// The user's label.
        opt label: String,
        /// Pinned by the user.
        plain pinned: bool,
        /// Total bytes.
        plain size: u64,
        /// Number of files.
        plain file_count: u32,
    }
}

mirror_record! {
    /// A file a scope holds now.
    SaveFileView <=> core::SaveFileView {
        /// Path relative to the location's folder.
        plain path: String,
        /// Size in bytes.
        plain size: u64,
        /// Modification time, Unix milliseconds.
        plain mtime_ms: i64,
    }
}

mirror_record! {
    /// What names a scope.
    ScopeRef <=> core::ScopeRef {
        /// Emulator id.
        plain emulator: String,
        /// Location id.
        plain location: String,
        /// The game, for a per-game location.
        opt game_id: i64,
    }
}

mirror_record! {
    /// A scope with what it holds now and its versions.
    SaveScope <=> core::SaveScope {
        /// Its identity.
        plain scope: ScopeRef,
        /// Name of the emulator.
        plain emulator_name: String,
        /// Label of the location (English).
        plain label: String,
        /// `per_game` or `shared`.
        plain kind: String,
        /// The console it is listed under.
        plain platform: String,
        /// Title of the game, for a per-game scope.
        opt game_title: String,
        /// The files it holds now.
        list files: SaveFileView,
        /// Bytes of those files.
        plain bytes: u64,
        /// Its versions, newest first.
        list versions: SaveVersion,
        /// The version that is what the emulator holds now.
        opt active: i64,
        /// Why it could not be read (a code).
        opt problem: String,
        /// The reach code, when the emulator cannot be reached.
        opt unreachable: String,
    }
}

mirror_record! {
    /// An installed emulator that has save data.
    SaveEmulator <=> core::SaveEmulator {
        /// Emulator id.
        plain id: String,
        /// Display name.
        plain name: String,
        /// Reach code.
        plain reach: String,
        /// The base folder.
        opt base: String,
        /// The user chose the folder.
        plain user_folder: bool,
        /// A device confirmed the data.
        plain verified: bool,
        /// The database's note.
        opt note: String,
        /// Its shared folders, which can be exported whole.
        list shared: SaveFolder,
    }
}

mirror_record! {
    /// A shared folder of an emulator.
    SaveFolder <=> core::SaveFolder {
        /// Location id.
        plain id: String,
        /// Label of the location (English).
        plain label: String,
    }
}

mirror_record! {
    /// The saves of one game.
    GameSaves <=> core::GameSaves {
        /// The emulators installed that have save data.
        list emulators: SaveEmulator,
        /// The scopes that concern the game.
        list scopes: SaveScope,
    }
}

/// A game that has saves. It only comes from the core, so it converts one way (like [`GameEntry`]).
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct SaveCard {
    /// The game.
    pub game: GameEntry,
    /// Versions of its saves.
    pub versions: u32,
    /// The latest moment known, Unix seconds; 0 when none.
    pub last_at: i64,
    /// It has save files of its own.
    pub own: bool,
    /// Its saves are, or may be, shared with other games.
    pub shared: bool,
    /// The reach code of an emulator of its console that cannot be reached.
    pub blocked: Option<String>,
}

impl From<core::SaveCard> for SaveCard {
    /// Field by field.
    fn from(c: core::SaveCard) -> Self {
        SaveCard {
            game: c.game.into(),
            versions: c.versions,
            last_at: c.last_at,
            own: c.own,
            shared: c.shared,
            blocked: c.blocked,
        }
    }
}

/// The games that have saves and the state of the emulators.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct SaveLibrary {
    /// The emulators installed that have save data.
    pub emulators: Vec<SaveEmulator>,
    /// The games, the latest activity first.
    pub games: Vec<SaveCard>,
}

impl From<core::SaveLibrary> for SaveLibrary {
    /// Field by field.
    fn from(l: core::SaveLibrary) -> Self {
        SaveLibrary {
            emulators: l.emulators.into_iter().map(Into::into).collect(),
            games: l.games.into_iter().map(Into::into).collect(),
        }
    }
}

mirror_record! {
    /// The result of a snapshot for one scope.
    ScopeOutcome <=> core::ScopeOutcome {
        /// The scope.
        plain scope: ScopeRef,
        /// `CREATED`, `UNCHANGED`, `EMPTY`, `UNREACHABLE`, `TOO_LARGE` or `FAILED`.
        plain status: String,
        /// The reach or error code.
        opt detail: String,
        /// The new snapshot.
        opt snapshot_id: i64,
    }
}

mirror_record! {
    /// The result of a restore.
    RestoreReport <=> core::RestoreReport {
        /// The safety copy made first.
        opt safety_snapshot: i64,
        /// Files written.
        plain written: u32,
    }
}

#[uniffi::export]
impl Core {
    /// Uses `files` to reach the emulators' files from now on. Call it once after opening.
    pub fn set_save_files(&self, files: Arc<dyn SaveFiles>) {
        self.service().set_save_access(Arc::new(Files(files)));
    }

    /// The installed emulators (among `packages`) that have save data, and whether each can be reached.
    pub fn save_emulators(&self, packages: Vec<String>) -> Res<Vec<SaveEmulator>> {
        let list = self.service().save_emulators(&packages)?;
        Ok(list.into_iter().map(Into::into).collect())
    }

    /// The saves of a game: its scopes with their files and versions.
    pub fn game_saves(&self, game_id: i64, packages: Vec<String>) -> Res<GameSaves> {
        Ok(self.service().game_saves(game_id, &packages)?.into())
    }

    /// The games that have saves, the latest activity first.
    pub fn save_library(&self, packages: Vec<String>) -> Res<SaveLibrary> {
        Ok(self.service().save_library(&packages)?.into())
    }

    /// A snapshot of a scope, asked by the user.
    pub fn snapshot_scope(
        &self,
        scope: ScopeRef,
        packages: Vec<String>,
        label: Option<String>,
    ) -> Res<ScopeOutcome> {
        let out = self
            .service()
            .snapshot_scope(&scope.into(), &packages, label.as_deref())?;
        Ok(out.into())
    }

    /// The snapshots at the end of a game (nothing when the user turned them off).
    pub fn snapshot_after_game(
        &self,
        game_id: i64,
        packages: Vec<String>,
    ) -> Res<Vec<ScopeOutcome>> {
        let out = self.service().snapshot_after_game(game_id, &packages)?;
        Ok(out.into_iter().map(Into::into).collect())
    }

    /// Restores a snapshot, copying the current state first.
    pub fn restore_snapshot(&self, snapshot_id: i64, packages: Vec<String>) -> Res<RestoreReport> {
        Ok(self
            .service()
            .restore_snapshot(snapshot_id, &packages)?
            .into())
    }

    /// Pins or unpins a snapshot.
    pub fn pin_snapshot(&self, snapshot_id: i64, pinned: bool) -> Res<()> {
        Ok(self.service().pin_snapshot(snapshot_id, pinned)?)
    }

    /// Sets or clears the label of a snapshot.
    pub fn label_snapshot(&self, snapshot_id: i64, label: Option<String>) -> Res<()> {
        Ok(self
            .service()
            .label_snapshot(snapshot_id, label.as_deref())?)
    }

    /// Deletes a snapshot.
    pub fn delete_snapshot(&self, snapshot_id: i64) -> Res<()> {
        Ok(self.service().delete_snapshot(snapshot_id)?)
    }

    /// Exports a snapshot as a ZIP in the export folder; the path.
    pub fn export_snapshot_zip(&self, snapshot_id: i64) -> Res<String> {
        Ok(self.service().export_snapshot_zip(snapshot_id)?)
    }

    /// Exports the files of a snapshot in the export folder; the folder.
    pub fn export_snapshot_raw(&self, snapshot_id: i64) -> Res<String> {
        Ok(self.service().export_snapshot_raw(snapshot_id)?)
    }

    /// Imports a ZIP (a file in the app's own folder) as a snapshot; its id.
    pub fn import_saves_zip(&self, path: String, scope: Option<ScopeRef>) -> Res<i64> {
        let scope: Option<core::ScopeRef> = scope.map(Into::into);
        Ok(self
            .service()
            .import_saves_zip(Path::new(&path), scope.as_ref())?)
    }

    /// Imports a file or folder (in the app's own folder) as a snapshot of `scope`; its id.
    pub fn import_saves_raw(&self, path: String, scope: ScopeRef) -> Res<i64> {
        Ok(self
            .service()
            .import_saves_raw(Path::new(&path), &scope.into())?)
    }

    /// Sets the folder the user chose for an emulator's saves (`None` removes it).
    pub fn set_save_folder(&self, emulator: String, path: Option<String>) -> Res<()> {
        Ok(self.service().set_save_folder(&emulator, path.as_deref())?)
    }

    /// Whether a snapshot is taken at the end of a game.
    pub fn saves_auto_snapshot(&self) -> Res<bool> {
        Ok(self.service().saves_auto_snapshot()?)
    }

    /// Turns the snapshot at the end of a game on or off.
    pub fn set_saves_auto_snapshot(&self, on: bool) -> Res<()> {
        Ok(self.service().set_saves_auto_snapshot(on)?)
    }

    /// Writes what the shared `location` of `emulator` holds now as a ZIP in the export folder; `None` when it is empty.
    pub fn export_shared_now(
        &self,
        emulator: String,
        location: String,
        packages: Vec<String>,
    ) -> Res<Option<String>> {
        Ok(self
            .service()
            .export_shared_now(&emulator, &location, &packages)?)
    }

    /// The files may have changed outside the launcher: the emulators' folders not found are searched again.
    pub fn saves_files_changed(&self) {
        self.service().saves_files_changed();
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::sync::Mutex;

    use saves::FileAccess;

    use super::*;

    /// Files in memory; `fail_chunk` makes the second block of a write fail.
    #[derive(Default)]
    struct Memory {
        /// Finished files.
        files: Mutex<HashMap<String, Vec<u8>>>,
        /// Files being written.
        open: Mutex<HashMap<String, Vec<u8>>>,
        /// Fail the second block.
        fail_chunk: bool,
    }

    impl SaveFiles for Memory {
        fn state(&self) -> SaveAccessState {
            SaveAccessState {
                storage_root: "/s".into(),
                all_files: true,
                android_data_direct: false,
                shizuku: ShizukuState::Ready,
            }
        }
        fn list(&self, _dir: String) -> Result<Vec<SaveEntry>, SaveFileError> {
            Ok(vec![])
        }
        fn stat(&self, path: String) -> Result<Option<SaveEntry>, SaveFileError> {
            let files = self.files.lock().map_err(|_| SaveFileError::Io)?;
            Ok(files.get(&path).map(|d| SaveEntry {
                name: path.clone(),
                is_dir: false,
                size: d.len() as u64,
                mtime_ms: 0,
            }))
        }
        fn read(&self, path: String, offset: u64, max: u32) -> Result<Vec<u8>, SaveFileError> {
            let files = self.files.lock().map_err(|_| SaveFileError::Io)?;
            let data = files.get(&path).ok_or(SaveFileError::NotFound)?;
            let from = (offset as usize).min(data.len());
            Ok(data[from..data.len().min(from + max as usize)].to_vec())
        }
        fn write_begin(&self, path: String) -> Result<(), SaveFileError> {
            self.open
                .lock()
                .map_err(|_| SaveFileError::Io)?
                .insert(path, vec![]);
            Ok(())
        }
        fn write_chunk(&self, path: String, bytes: Vec<u8>) -> Result<(), SaveFileError> {
            let mut open = self.open.lock().map_err(|_| SaveFileError::Io)?;
            let buf = open.get_mut(&path).ok_or(SaveFileError::Io)?;
            if self.fail_chunk && !buf.is_empty() {
                return Err(SaveFileError::Denied);
            }
            buf.extend(bytes);
            Ok(())
        }
        fn write_finish(&self, path: String, _mtime_ms: i64) -> Result<(), SaveFileError> {
            let data = self
                .open
                .lock()
                .map_err(|_| SaveFileError::Io)?
                .remove(&path)
                .ok_or(SaveFileError::Io)?;
            self.files
                .lock()
                .map_err(|_| SaveFileError::Io)?
                .insert(path, data);
            Ok(())
        }
        fn write_abort(&self, path: String) {
            if let Ok(mut open) = self.open.lock() {
                open.remove(&path);
            }
        }
        fn remove(&self, path: String) -> Result<(), SaveFileError> {
            self.files
                .lock()
                .map_err(|_| SaveFileError::Io)?
                .remove(&path);
            Ok(())
        }
    }

    #[test]
    fn a_file_written_through_the_bridge_reads_back_in_blocks(
    ) -> Result<(), Box<dyn std::error::Error>> {
        let files = Files(Arc::new(Memory::default()));
        let data = vec![7u8; READ_CHUNK_BYTES * 2 + 5];
        assert_eq!(files.write("/a/b", &mut &data[..], 0)?, data.len() as u64);
        let mut back = Vec::new();
        files.open("/a/b")?.read_to_end(&mut back)?;
        assert_eq!(back, data);
        assert!(matches!(
            files.open("/none"),
            Err(saves::AccessError::NotFound)
        ));
        Ok(())
    }

    #[test]
    fn a_failed_write_is_aborted_and_leaves_no_file() -> Result<(), Box<dyn std::error::Error>> {
        let memory = Arc::new(Memory {
            fail_chunk: true,
            ..Memory::default()
        });
        let files = Files(memory.clone());
        let data = vec![1u8; READ_CHUNK_BYTES * 2];
        assert_eq!(
            files.write("/a", &mut &data[..], 0),
            Err(saves::AccessError::Denied)
        );
        assert!(memory.open.lock().map_err(|_| "lock")?.is_empty());
        assert!(memory.stat("/a".into())?.is_none());
        Ok(())
    }
}

/// Versions of a game the Saves Pod lists before the user asks for all of them.
#[uniffi::export]
pub fn saves_shown_versions() -> u32 {
    zl_config::saves::SHOWN_VERSIONS
}
