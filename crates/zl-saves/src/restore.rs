//! Restoring a snapshot into the emulator's folder, in the order of `docs/spec/saves.md` §7:
//! check the blobs, copy the current state away, write, read back, then remove what is extra.

use std::collections::HashSet;

use crate::access::FileAccess;
use crate::blobs::{sha256_of, BlobStore};
use crate::error::SaveError;
use crate::locate::Found;
use crate::snapshot::FileRecord;

/// What a restore does to the folder `root`.
pub struct Restore<'a> {
    /// Absolute folder the snapshot's paths are relative to.
    pub root: &'a str,
    /// The files of the snapshot.
    pub files: &'a [FileRecord],
    /// The files that are there now (to remove the extra ones).
    pub current: &'a [Found],
    /// Whether the files that are there now and not in the snapshot are removed.
    pub remove_extra: bool,
}

/// Checks that every blob of `files` is in the store and hashes to its name.
pub fn verify_blobs(blobs: &BlobStore, files: &[FileRecord]) -> Result<(), SaveError> {
    files.iter().try_for_each(|f| blobs.verify(&f.sha256))
}

/// Restores `plan`. `safety` takes the copy of the current state and runs after the blobs are
/// checked and before the first byte is written; if it fails nothing is touched
/// ([`SaveError::SafetyFailed`]).
pub fn restore(
    access: &dyn FileAccess,
    blobs: &BlobStore,
    plan: &Restore<'_>,
    safety: &mut dyn FnMut() -> Result<(), SaveError>,
) -> Result<(), SaveError> {
    verify_blobs(blobs, plan.files)?;
    safety().map_err(|_| SaveError::SafetyFailed)?;
    for file in plan.files {
        write_one(access, blobs, plan.root, file)?;
    }
    for file in plan.files {
        read_back(access, plan.root, file)?;
    }
    if plan.remove_extra {
        let keep: HashSet<&str> = plan.files.iter().map(|f| f.path.as_str()).collect();
        for extra in plan
            .current
            .iter()
            .filter(|c| !keep.contains(c.rel.as_str()))
        {
            access
                .remove(&format!("{}/{}", plan.root, extra.rel))
                .map_err(|_| SaveError::WriteFailed)?;
        }
    }
    Ok(())
}

/// Writes one file of the snapshot from its blob.
fn write_one(
    access: &dyn FileAccess,
    blobs: &BlobStore,
    root: &str,
    file: &FileRecord,
) -> Result<(), SaveError> {
    let mut blob = blobs.open_blob(&file.sha256)?;
    access
        .write(&format!("{root}/{}", file.path), &mut blob, file.mtime_ms)
        .map(|_| ())
        .map_err(|_| SaveError::WriteFailed)
}

/// Reads a written file again and compares its hash and size with the record.
fn read_back(access: &dyn FileAccess, root: &str, file: &FileRecord) -> Result<(), SaveError> {
    let mut reader = access
        .open(&format!("{root}/{}", file.path))
        .map_err(|_| SaveError::VerifyFailed)?;
    let read = sha256_of(&mut reader).map_err(|_| SaveError::VerifyFailed)?;
    if read.sha256 == file.sha256 && read.size == file.size {
        Ok(())
    } else {
        Err(SaveError::VerifyFailed)
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::error::Error;
    use std::fs;
    use std::io::Read;

    use super::*;
    use crate::access::{AccessError, AccessState, Entry, LocalFs};
    use crate::locate::scan;
    use crate::snapshot::capture;
    use zl_platforms::{SaveKind, SaveLocation};

    /// A shared location over the whole folder.
    fn whole(kind: SaveKind) -> SaveLocation {
        SaveLocation {
            id: "a".into(),
            kind,
            label: "A".into(),
            dir: String::new(),
            include: vec![],
            exclude: vec![],
            platforms: vec![],
        }
    }

    /// A folder with two saves, a store, and a capture of the folder.
    struct Fixture {
        /// Keeps the folders alive.
        _dir: tempfile::TempDir,
        /// The emulator's folder.
        root: String,
        /// The store.
        blobs: BlobStore,
        /// What the folder held when captured.
        files: Vec<FileRecord>,
    }

    /// Builds the fixture.
    fn fixture() -> Result<Fixture, Box<dyn Error>> {
        let dir = tempfile::tempdir()?;
        let root = dir.path().join("emu");
        fs::create_dir_all(&root)?;
        fs::write(root.join("a.sav"), b"first")?;
        fs::write(root.join("b.sav"), b"second")?;
        let blobs = BlobStore::open(&dir.path().join("store"))?;
        let root = root.to_string_lossy().into_owned();
        let fs_ = LocalFs::new("/s");
        let found = scan(&fs_, &root, &whole(SaveKind::Shared), None)?.ok_or("na")?;
        let files = capture(&fs_, &blobs, &root, &found)?.files;
        Ok(Fixture {
            _dir: dir,
            root,
            blobs,
            files,
        })
    }

    #[test]
    fn restore_brings_back_the_old_content_after_the_safety_copy() -> Result<(), Box<dyn Error>> {
        let fx = fixture()?;
        fs::write(format!("{}/a.sav", fx.root), b"CHANGED")?;
        fs::write(format!("{}/extra.sav", fx.root), b"new")?;
        let local = LocalFs::new("/s");
        let current = scan(&local, &fx.root, &whole(SaveKind::Shared), None)?.unwrap_or_default();
        let ran = Cell::new(false);
        let mut safety = || {
            // At this moment nothing has been written yet.
            assert_eq!(
                fs::read(format!("{}/a.sav", fx.root)).map_err(|_| SaveError::Io)?,
                b"CHANGED"
            );
            ran.set(true);
            Ok(())
        };
        let plan = Restore {
            root: &fx.root,
            files: &fx.files,
            current: &current,
            remove_extra: true,
        };
        restore(&local, &fx.blobs, &plan, &mut safety)?;
        assert!(ran.get());
        assert_eq!(fs::read(format!("{}/a.sav", fx.root))?, b"first");
        assert!(!std::path::Path::new(&format!("{}/extra.sav", fx.root)).exists());
        Ok(())
    }

    #[test]
    fn a_shared_restore_keeps_the_files_it_does_not_know() -> Result<(), Box<dyn Error>> {
        let fx = fixture()?;
        fs::write(format!("{}/extra.sav", fx.root), b"new")?;
        let local = LocalFs::new("/s");
        let current = scan(&local, &fx.root, &whole(SaveKind::Shared), None)?.unwrap_or_default();
        let plan = Restore {
            root: &fx.root,
            files: &fx.files,
            current: &current,
            remove_extra: false,
        };
        restore(&local, &fx.blobs, &plan, &mut || Ok(()))?;
        assert!(std::path::Path::new(&format!("{}/extra.sav", fx.root)).exists());
        Ok(())
    }

    #[test]
    fn nothing_is_written_when_a_blob_is_corrupt_or_the_safety_copy_fails(
    ) -> Result<(), Box<dyn Error>> {
        let fx = fixture()?;
        fs::write(format!("{}/a.sav", fx.root), b"CHANGED")?;
        let local = LocalFs::new("/s");
        let plan = Restore {
            root: &fx.root,
            files: &fx.files,
            current: &[],
            remove_extra: false,
        };
        let failing = restore(&local, &fx.blobs, &plan, &mut || Err(SaveError::Io));
        assert_eq!(failing, Err(SaveError::SafetyFailed));
        assert_eq!(fs::read(format!("{}/a.sav", fx.root))?, b"CHANGED");
        fs::write(fx.blobs.path_of(&fx.files[1].sha256), b"tampered")?;
        let ran = Cell::new(false);
        let corrupt = restore(&local, &fx.blobs, &plan, &mut || {
            ran.set(true);
            Ok(())
        });
        assert_eq!(corrupt, Err(SaveError::BlobCorrupt));
        assert!(
            !ran.get(),
            "the safety copy comes after the blobs are checked"
        );
        assert_eq!(fs::read(format!("{}/a.sav", fx.root))?, b"CHANGED");
        Ok(())
    }

    /// A file system whose reads of one file come back wrong, as a failing card would.
    struct Lying(LocalFs);

    impl FileAccess for Lying {
        fn state(&self) -> AccessState {
            self.0.state()
        }
        fn list(&self, dir: &str) -> Result<Vec<Entry>, AccessError> {
            self.0.list(dir)
        }
        fn stat(&self, path: &str) -> Result<Option<Entry>, AccessError> {
            self.0.stat(path)
        }
        fn open(&self, path: &str) -> Result<Box<dyn Read + Send>, AccessError> {
            if path.ends_with("b.sav") {
                return Ok(Box::new(&b"garbage"[..]));
            }
            self.0.open(path)
        }
        fn write(
            &self,
            path: &str,
            source: &mut dyn Read,
            mtime_ms: i64,
        ) -> Result<u64, AccessError> {
            self.0.write(path, source, mtime_ms)
        }
        fn remove(&self, path: &str) -> Result<(), AccessError> {
            self.0.remove(path)
        }
    }

    #[test]
    fn a_file_that_does_not_read_back_is_reported() -> Result<(), Box<dyn Error>> {
        let fx = fixture()?;
        let plan = Restore {
            root: &fx.root,
            files: &fx.files,
            current: &[],
            remove_extra: false,
        };
        let result = restore(&Lying(LocalFs::new("/s")), &fx.blobs, &plan, &mut || Ok(()));
        assert_eq!(result, Err(SaveError::VerifyFailed));
        Ok(())
    }
}
