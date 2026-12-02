//! Putting a game folder where a client scans for games: nothing when it is already there, else
//! a rename on the same volume, else a copy that is compared byte by byte before the original
//! goes. The "copy instead of move" option keeps the original.

use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};

use zl_config::pc_games::{COPY_BUFFER_BYTES, WRITE_PROBE_NAME};
use zl_saves::Tier;

use super::PcError;

/// Whether `storage` is a folder we can create things in: a probe folder is made and removed.
fn is_writable_dir(storage: &Path) -> bool {
    let probe = storage.join(WRITE_PROBE_NAME);
    if fs::create_dir(&probe).is_err() {
        return false;
    }
    fs::remove_dir(&probe).is_ok()
}

/// Whether `storage` can only be written with privileges: it is inside `Android/data` or
/// `Android/obb` (the rule of the saves, [`Tier`]) and the core cannot write there itself (as it
/// can on Android 10 and before with all-files access). A folder that cannot be written outside
/// those places is just unreachable.
pub(crate) fn needs_privileged(storage: &Path) -> bool {
    Tier::of(&storage.to_string_lossy()) == Tier::Restricted
        && !(storage.is_dir() && is_writable_dir(storage))
}

/// Whether `folder` is an immediate sub-folder of `storage` (symbolic links resolved).
fn is_inside(folder: &Path, storage: &Path) -> bool {
    let (Ok(folder), Ok(storage)) = (folder.canonicalize(), storage.canonicalize()) else {
        return false;
    };
    folder.parent() == Some(storage.as_path())
}

/// Whether both files hold the same bytes, read in blocks of `COPY_BUFFER_BYTES`.
fn same_content(a: &Path, b: &Path) -> bool {
    let (Ok(mut fa), Ok(mut fb)) = (File::open(a), File::open(b)) else {
        return false;
    };
    let mut buf_a = vec![0u8; COPY_BUFFER_BYTES];
    let mut buf_b = vec![0u8; COPY_BUFFER_BYTES];
    loop {
        let Ok(n) = fa.read(&mut buf_a) else {
            return false;
        };
        if n == 0 {
            return fb.read(&mut buf_b).is_ok_and(|m| m == 0);
        }
        if fb.read_exact(&mut buf_b[..n]).is_err() || buf_a[..n] != buf_b[..n] {
            return false;
        }
    }
}

/// Copies `from` into `to` (created), file by file, and compares every file with its copy. A
/// symbolic link or any failure is an error; the caller removes what was copied.
fn copy_tree(from: &Path, to: &Path) -> std::io::Result<()> {
    fs::create_dir(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        let kind = entry.file_type()?;
        if kind.is_dir() {
            copy_tree(&entry.path(), &target)?;
        } else if kind.is_file() {
            fs::copy(entry.path(), &target)?;
            if !same_content(&entry.path(), &target) {
                return Err(std::io::Error::other("copy differs from the original"));
            }
        } else {
            return Err(std::io::Error::other("not a regular file"));
        }
    }
    Ok(())
}

/// Copies the folder, verified; a partial copy is removed on failure. A target that exists is
/// never touched.
fn copy_verified(from: &Path, to: &Path) -> Result<(), PcError> {
    if to.exists() {
        return Err(PcError::MoveFailed);
    }
    copy_tree(from, to).map_err(|_| {
        let _ = fs::remove_dir_all(to);
        PcError::MoveFailed
    })
}

/// Moves `folder` to `to` the slow way: verified copy, then the original is deleted.
pub(crate) fn move_by_copy(folder: &Path, to: &Path) -> Result<(), PcError> {
    copy_verified(folder, to)?;
    fs::remove_dir_all(folder).map_err(|_| PcError::MoveFailed)
}

/// Where the game folder will be once placed under `storage`: where it is when it is already an
/// immediate sub-folder of it, else `storage/<name>`. Touches nothing.
pub(crate) fn planned_folder(folder: &Path, storage: &Path) -> PathBuf {
    match folder.file_name() {
        Some(name) if !is_inside(folder, storage) => storage.join(name),
        _ => folder.to_path_buf(),
    }
}

/// Puts the game folder where the client under `storage` finds it and returns that place (see
/// [`planned_folder`]). `StorageUnreachable` when `storage` is not a writable folder, `MoveFailed` when the
/// target name is taken or the copy fails.
pub(crate) fn place_in_storage(
    folder: &Path,
    storage: &Path,
    copy_instead: bool,
) -> Result<PathBuf, PcError> {
    if !storage.is_dir() || !is_writable_dir(storage) {
        return Err(PcError::StorageUnreachable);
    }
    if is_inside(folder, storage) {
        return Ok(folder.to_path_buf());
    }
    let name = folder.file_name().ok_or(PcError::MoveFailed)?;
    let target = storage.join(name);
    if target.exists() {
        return Err(PcError::MoveFailed);
    }
    if copy_instead {
        copy_verified(folder, &target)?;
    } else if fs::rename(folder, &target).is_err() {
        move_by_copy(folder, &target)?;
    }
    Ok(target)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Result type of the tests.
    type Res = Result<(), Box<dyn std::error::Error>>;

    /// A folder with a file at the root and one in a sub-folder.
    fn sample(root: &Path) -> Result<PathBuf, std::io::Error> {
        let dir = root.join("Game");
        fs::create_dir_all(dir.join("bin"))?;
        fs::write(dir.join("a.txt"), b"alpha")?;
        fs::write(dir.join("bin/b.dat"), vec![7u8; COPY_BUFFER_BYTES + 5])?;
        Ok(dir)
    }

    /// The copy fallback moves everything (also across blocks) and removes the original.
    #[test]
    fn move_by_copy_moves_the_whole_tree() -> Res {
        let tmp = tempfile::tempdir()?;
        let from = sample(tmp.path())?;
        let to = tmp.path().join("Elsewhere");
        assert_eq!(move_by_copy(&from, &to), Ok(()));
        assert!(!from.exists());
        assert_eq!(fs::read(to.join("a.txt"))?, b"alpha");
        assert_eq!(fs::read(to.join("bin/b.dat"))?.len(), COPY_BUFFER_BYTES + 5);
        Ok(())
    }

    /// A copy that differs from its original is detected, even when only the tail changed.
    #[test]
    fn the_comparison_notices_a_difference() -> Res {
        let tmp = tempfile::tempdir()?;
        let a = tmp.path().join("a");
        let b = tmp.path().join("b");
        let mut bytes = vec![1u8; COPY_BUFFER_BYTES + 10];
        fs::write(&a, &bytes)?;
        fs::write(&b, &bytes)?;
        assert!(same_content(&a, &b));
        let last = bytes.len() - 1;
        bytes[last] = 9;
        fs::write(&b, &bytes)?;
        assert!(!same_content(&a, &b));
        fs::write(&b, &bytes[..bytes.len() - 1])?;
        fs::write(&a, &bytes)?;
        assert!(!same_content(&a, &b), "a shorter copy differs");
        Ok(())
    }

    /// A taken target is refused and neither it nor the original is touched.
    #[test]
    fn a_taken_target_is_left_alone() -> Res {
        let tmp = tempfile::tempdir()?;
        let from = sample(tmp.path())?;
        let to = tmp.path().join("Target");
        fs::create_dir(&to)?;
        assert_eq!(move_by_copy(&from, &to), Err(PcError::MoveFailed));
        assert!(from.join("a.txt").exists(), "the original is untouched");
        assert!(to.is_dir(), "the target is untouched");
        Ok(())
    }
}
