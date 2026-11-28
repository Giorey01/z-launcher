//! Access to the emulators' files: the trait the app implements (Kotlin owns what Android
//! imposes), the level a path needs and the reach codes the user sees (`docs/spec/saves.md` §4,
//! §5), plus the implementation over `std::fs` used for the app's own folder, tests and desktops.

use std::fs::{self, File};
use std::io::{self, Read};
use std::path::Path;
use std::time::UNIX_EPOCH;

use thiserror::Error;

/// A file or folder found by [`FileAccess::list`] or [`FileAccess::stat`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// Name, without the folder.
    pub name: String,
    /// Whether it is a folder.
    pub is_dir: bool,
    /// Size in bytes (0 for a folder).
    pub size: u64,
    /// Last modification, Unix milliseconds (0 when unknown).
    pub mtime_ms: i64,
}

/// Why a file operation failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum AccessError {
    /// The path does not exist.
    #[error("not_found")]
    NotFound,
    /// The system refused.
    #[error("denied")]
    Denied,
    /// The service needed for this path (Shizuku) is not there.
    #[error("unreachable")]
    Unreachable,
    /// Any other failure.
    #[error("io")]
    Io,
}

impl From<io::Error> for AccessError {
    /// Maps the kinds the vault tells apart.
    fn from(e: io::Error) -> Self {
        match e.kind() {
            io::ErrorKind::NotFound => AccessError::NotFound,
            io::ErrorKind::PermissionDenied => AccessError::Denied,
            _ => AccessError::Io,
        }
    }
}

/// The files of the emulators, as the app can reach them. Paths are absolute with `/`.
pub trait FileAccess: Send + Sync {
    /// What the app can reach right now.
    fn state(&self) -> AccessState;
    /// The direct children of `dir`.
    fn list(&self, dir: &str) -> Result<Vec<Entry>, AccessError>;
    /// The entry at `path`, `None` when there is none.
    fn stat(&self, path: &str) -> Result<Option<Entry>, AccessError>;
    /// A reader over the content of the file at `path`.
    fn open(&self, path: &str) -> Result<Box<dyn Read + Send>, AccessError>;
    /// Writes `source` to `path`, creating the folders above it. It is atomic: afterwards the file
    /// is whole or what it was before. The modification time is set to `mtime_ms` when positive.
    fn write(&self, path: &str, source: &mut dyn Read, mtime_ms: i64) -> Result<u64, AccessError>;
    /// Removes the file at `path` (a missing file is not an error).
    fn remove(&self, path: &str) -> Result<(), AccessError>;
}

/// What the user gave the launcher about Shizuku.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShizukuState {
    /// The app is not installed.
    NotInstalled,
    /// Installed, but its service is not running.
    NotRunning,
    /// Running, but the launcher has no permission.
    NoPermission,
    /// Running and the launcher may use it.
    Ready,
}

/// What the app can reach: the facts the core decides reachability from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccessState {
    /// Root of the shared storage (`/storage/emulated/0`).
    pub storage_root: String,
    /// The user gave access to all files.
    pub all_files: bool,
    /// All-files access also opens `Android/data` (Android 10 and earlier).
    pub android_data_direct: bool,
    /// State of Shizuku.
    pub shizuku: ShizukuState,
}

/// The level a path needs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tier {
    /// Plain shared storage.
    Direct,
    /// Inside `Android/data` or `Android/obb`.
    Restricted,
}

impl Tier {
    /// The level of `path`: restricted when two consecutive segments are `Android` and `data` or
    /// `obb` (any case, as the file systems of shared storage ignore it).
    pub fn of(path: &str) -> Tier {
        let segs: Vec<&str> = path.split('/').filter(|s| !s.is_empty()).collect();
        let hit = segs.windows(2).any(|w| {
            w[0].eq_ignore_ascii_case("android")
                && (w[1].eq_ignore_ascii_case("data") || w[1].eq_ignore_ascii_case("obb"))
        });
        if hit {
            Tier::Restricted
        } else {
            Tier::Direct
        }
    }
}

/// Whether a base can be read, and if not why. The codes are the spec's §5.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reach {
    /// The base can be read.
    Ready,
    /// Access to all files is missing.
    NeedsAllFiles,
    /// `Android/data` and Shizuku is not installed.
    ShizukuNotInstalled,
    /// `Android/data` and Shizuku is not running.
    ShizukuNotRunning,
    /// `Android/data` and the launcher has no permission from Shizuku.
    ShizukuNoPermission,
    /// No candidate folder exists.
    FolderNotFound,
    /// The emulator is not installed.
    NotInstalled,
}

impl Reach {
    /// The stable code of the spec.
    pub fn code(self) -> &'static str {
        match self {
            Reach::Ready => "READY",
            Reach::NeedsAllFiles => "NEEDS_ALL_FILES",
            Reach::ShizukuNotInstalled => "SHIZUKU_NOT_INSTALLED",
            Reach::ShizukuNotRunning => "SHIZUKU_NOT_RUNNING",
            Reach::ShizukuNoPermission => "SHIZUKU_NO_PERMISSION",
            Reach::FolderNotFound => "FOLDER_NOT_FOUND",
            Reach::NotInstalled => "NOT_INSTALLED",
        }
    }
}

impl AccessState {
    /// Whether a path of level `tier` can be read with what the user gave.
    pub fn reach(&self, tier: Tier) -> Reach {
        match tier {
            Tier::Direct if self.all_files => Reach::Ready,
            Tier::Direct => Reach::NeedsAllFiles,
            Tier::Restricted if self.all_files && self.android_data_direct => Reach::Ready,
            Tier::Restricted => match self.shizuku {
                ShizukuState::Ready => Reach::Ready,
                ShizukuState::NotInstalled => Reach::ShizukuNotInstalled,
                ShizukuState::NotRunning => Reach::ShizukuNotRunning,
                ShizukuState::NoPermission => Reach::ShizukuNoPermission,
            },
        }
    }
}

/// [`FileAccess`] over `std::fs`: everything is reachable. Used for the app's own folder, for
/// the tests and until the app registers its own access.
#[derive(Debug, Clone)]
pub struct LocalFs {
    /// The state it reports.
    state: AccessState,
}

impl LocalFs {
    /// A local file system whose storage root is `storage_root` and where everything is reachable.
    pub fn new(storage_root: &str) -> LocalFs {
        LocalFs {
            state: AccessState {
                storage_root: storage_root.to_string(),
                all_files: true,
                android_data_direct: true,
                shizuku: ShizukuState::Ready,
            },
        }
    }

    /// The same file system reporting `state` (to test what the user has not given).
    pub fn with_state(mut self, state: AccessState) -> LocalFs {
        self.state = state;
        self
    }
}

/// Modification time of metadata in Unix milliseconds, 0 when unknown.
fn mtime_of(meta: &fs::Metadata) -> i64 {
    meta.modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_millis() as i64)
}

/// The entry of a path from its metadata.
fn entry_of(name: String, meta: &fs::Metadata) -> Entry {
    Entry {
        name,
        is_dir: meta.is_dir(),
        size: if meta.is_dir() { 0 } else { meta.len() },
        mtime_ms: mtime_of(meta),
    }
}

impl FileAccess for LocalFs {
    /// The state given at construction.
    fn state(&self) -> AccessState {
        self.state.clone()
    }

    /// Lists a folder.
    fn list(&self, dir: &str) -> Result<Vec<Entry>, AccessError> {
        let mut out = Vec::new();
        for item in fs::read_dir(dir)? {
            let item = item?;
            let meta = item.metadata()?;
            out.push(entry_of(
                item.file_name().to_string_lossy().into_owned(),
                &meta,
            ));
        }
        out.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(out)
    }

    /// Looks at a path.
    fn stat(&self, path: &str) -> Result<Option<Entry>, AccessError> {
        match fs::metadata(path) {
            Ok(meta) => {
                let name = Path::new(path)
                    .file_name()
                    .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
                Ok(Some(entry_of(name, &meta)))
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e.into()),
        }
    }

    /// Opens a file for reading.
    fn open(&self, path: &str) -> Result<Box<dyn Read + Send>, AccessError> {
        Ok(Box::new(File::open(path)?))
    }

    /// Writes next to the target, then renames.
    fn write(&self, path: &str, source: &mut dyn Read, mtime_ms: i64) -> Result<u64, AccessError> {
        let target = Path::new(path);
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent)?;
        }
        let mut part_name = target.as_os_str().to_owned();
        part_name.push(".zlpart");
        let part = std::path::PathBuf::from(part_name);
        let copied = copy_to(&part, source).inspect_err(|_| {
            let _ = fs::remove_file(&part);
        })?;
        if mtime_ms > 0 {
            set_mtime(&part, mtime_ms);
        }
        fs::rename(&part, target).inspect_err(|_| {
            let _ = fs::remove_file(&part);
        })?;
        Ok(copied)
    }

    /// Removes a file.
    fn remove(&self, path: &str) -> Result<(), AccessError> {
        match fs::remove_file(path) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e.into()),
            _ => Ok(()),
        }
    }
}

/// Copies `source` into a new file at `to`.
fn copy_to(to: &Path, source: &mut dyn Read) -> Result<u64, AccessError> {
    let mut file = File::create(to)?;
    Ok(io::copy(source, &mut file)?)
}

/// Sets the modification time of `path`; a failure is ignored (the content is what matters).
fn set_mtime(path: &Path, mtime_ms: i64) {
    let time = UNIX_EPOCH + std::time::Duration::from_millis(mtime_ms.unsigned_abs());
    if let Ok(file) = File::options().write(true).open(path) {
        let _ = file.set_modified(time);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A state with the given gifts.
    fn state(all: bool, direct_data: bool, shizuku: ShizukuState) -> AccessState {
        AccessState {
            storage_root: "/s".into(),
            all_files: all,
            android_data_direct: direct_data,
            shizuku,
        }
    }

    #[test]
    fn android_data_and_obb_are_restricted_anywhere_in_the_path() {
        assert_eq!(
            Tier::of("/storage/emulated/0/Android/data/x/files"),
            Tier::Restricted
        );
        assert_eq!(
            Tier::of("/storage/1234-ABCD/android/OBB/x"),
            Tier::Restricted
        );
        assert_eq!(
            Tier::of("/storage/emulated/0/RetroArch/saves"),
            Tier::Direct
        );
        assert_eq!(Tier::of("/storage/emulated/0/Android"), Tier::Direct);
        assert_eq!(
            Tier::of("/storage/emulated/0/Games/Android/dataset"),
            Tier::Direct
        );
    }

    #[test]
    fn reach_follows_what_the_user_gave() {
        let none = state(false, false, ShizukuState::NotInstalled);
        assert_eq!(none.reach(Tier::Direct), Reach::NeedsAllFiles);
        assert_eq!(none.reach(Tier::Restricted), Reach::ShizukuNotInstalled);
        let files = state(true, false, ShizukuState::NotRunning);
        assert_eq!(files.reach(Tier::Direct), Reach::Ready);
        assert_eq!(files.reach(Tier::Restricted), Reach::ShizukuNotRunning);
        let nop = state(true, false, ShizukuState::NoPermission);
        assert_eq!(nop.reach(Tier::Restricted), Reach::ShizukuNoPermission);
        let ready = state(false, false, ShizukuState::Ready);
        assert_eq!(ready.reach(Tier::Restricted), Reach::Ready);
        assert_eq!(ready.reach(Tier::Direct), Reach::NeedsAllFiles);
        let old = state(true, true, ShizukuState::NotInstalled);
        assert_eq!(old.reach(Tier::Restricted), Reach::Ready);
    }

    #[test]
    fn local_write_is_atomic_and_sets_the_time() -> Result<(), Box<dyn std::error::Error>> {
        let dir = tempfile::tempdir()?;
        let fs = LocalFs::new("/s");
        let path = dir.path().join("a/b/card.ps2");
        let path = path.to_string_lossy();
        let n = fs.write(&path, &mut &b"hello"[..], 1_700_000_000_000)?;
        assert_eq!(n, 5);
        let entry = fs.stat(&path)?.ok_or("missing")?;
        assert_eq!((entry.size, entry.mtime_ms), (5, 1_700_000_000_000));
        let names: Vec<String> = fs
            .list(&dir.path().join("a/b").to_string_lossy())?
            .into_iter()
            .map(|e| e.name)
            .collect();
        assert_eq!(
            names,
            vec!["card.ps2".to_string()],
            "no temporary file is left"
        );
        fs.remove(&path)?;
        fs.remove(&path)?;
        assert_eq!(fs.stat(&path)?, None);
        Ok(())
    }
}
