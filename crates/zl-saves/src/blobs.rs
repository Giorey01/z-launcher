//! The store of file contents, named by their SHA-256 (`docs/spec/saves.md` §6, §9). A file is
//! hashed and copied in one pass; a content already there is not written again.

use std::collections::HashSet;
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use ring::digest::{Context, SHA256};
use zl_config::saves as cfg;

use crate::error::SaveError;

/// Numbers the temporary files so two writers in one process never share a name.
static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

/// A stored content: its hash and size.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ingested {
    /// Lower-case hex SHA-256 of the content.
    pub sha256: String,
    /// Size in bytes.
    pub size: u64,
}

/// Lower-case hex of `bytes`.
pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Whether `text` looks like a SHA-256 in lower-case hex: 64 hex digits.
pub fn is_sha256(text: &str) -> bool {
    text.len() == 64 && text.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// The SHA-256 of what `reader` gives, read in chunks; with the number of bytes.
pub fn sha256_of(reader: &mut dyn Read) -> Result<Ingested, SaveError> {
    let mut ctx = Context::new(&SHA256);
    let mut buf = vec![0u8; cfg::READ_CHUNK_BYTES];
    let mut size = 0u64;
    loop {
        let n = read_some(reader, &mut buf)?;
        if n == 0 {
            break;
        }
        ctx.update(&buf[..n]);
        size += n as u64;
    }
    Ok(Ingested {
        sha256: hex(ctx.finish().as_ref()),
        size,
    })
}

/// One read that retries when interrupted.
fn read_some(reader: &mut dyn Read, buf: &mut [u8]) -> Result<usize, SaveError> {
    loop {
        match reader.read(buf) {
            Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
            Err(_) => return Err(SaveError::ReadFailed),
            Ok(n) => return Ok(n),
        }
    }
}

/// The folder of blobs and its scratch folder.
#[derive(Debug, Clone)]
pub struct BlobStore {
    /// `<store>/blobs`.
    blobs: PathBuf,
    /// `<store>/tmp`.
    tmp: PathBuf,
}

impl BlobStore {
    /// Opens the store under `root` (created if needed) and empties the scratch folder, where only
    /// the leftovers of an interrupted run can be.
    pub fn open(root: &Path) -> Result<BlobStore, SaveError> {
        let store = BlobStore {
            blobs: root.join("blobs"),
            tmp: root.join("tmp"),
        };
        fs::create_dir_all(&store.blobs)?;
        let _ = fs::remove_dir_all(&store.tmp);
        fs::create_dir_all(&store.tmp)?;
        Ok(store)
    }

    /// The scratch folder, for files that live while an operation runs.
    pub fn scratch(&self) -> &Path {
        &self.tmp
    }

    /// Where the blob `sha256` lives (whether or not it exists).
    pub fn path_of(&self, sha256: &str) -> PathBuf {
        self.blobs
            .join(sha256.get(..2).unwrap_or("00"))
            .join(sha256)
    }

    /// Whether the blob exists.
    pub fn contains(&self, sha256: &str) -> bool {
        is_sha256(sha256) && self.path_of(sha256).is_file()
    }

    /// Reads `reader` to the end into the store, hashing as it goes. The blob is named by the hash
    /// found; an existing one is kept. The source is read once.
    pub fn ingest(&self, reader: &mut dyn Read) -> Result<Ingested, SaveError> {
        let temp = self.tmp.join(format!(
            "{}-{}",
            std::process::id(),
            TEMP_COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        let result = self.ingest_into(reader, &temp);
        if result.is_err() {
            let _ = fs::remove_file(&temp);
        }
        result
    }

    /// The body of [`BlobStore::ingest`], writing through `temp`.
    fn ingest_into(&self, reader: &mut dyn Read, temp: &Path) -> Result<Ingested, SaveError> {
        let mut out = File::create(temp)?;
        let mut ctx = Context::new(&SHA256);
        let mut buf = vec![0u8; cfg::READ_CHUNK_BYTES];
        let mut size = 0u64;
        loop {
            let n = read_some(reader, &mut buf)?;
            if n == 0 {
                break;
            }
            ctx.update(&buf[..n]);
            out.write_all(&buf[..n])?;
            size += n as u64;
        }
        out.flush()?;
        drop(out);
        let sha256 = hex(ctx.finish().as_ref());
        let target = self.path_of(&sha256);
        if target.is_file() {
            fs::remove_file(temp)?;
        } else {
            if let Some(parent) = target.parent() {
                fs::create_dir_all(parent)?;
            }
            fs::rename(temp, &target)?;
        }
        Ok(Ingested { sha256, size })
    }

    /// Opens a blob for reading; [`SaveError::BlobMissing`] when it is not there.
    pub fn open_blob(&self, sha256: &str) -> Result<File, SaveError> {
        if !is_sha256(sha256) {
            return Err(SaveError::BlobMissing);
        }
        File::open(self.path_of(sha256)).map_err(|e| match e.kind() {
            io::ErrorKind::NotFound => SaveError::BlobMissing,
            _ => SaveError::Io,
        })
    }

    /// Reads a blob again and checks that it hashes to its name.
    pub fn verify(&self, sha256: &str) -> Result<(), SaveError> {
        let mut file = self.open_blob(sha256)?;
        match sha256_of(&mut file)?.sha256 == sha256 {
            true => Ok(()),
            false => Err(SaveError::BlobCorrupt),
        }
    }

    /// Deletes every blob that is not in `keep`; the number deleted.
    pub fn retain(&self, keep: &HashSet<String>) -> Result<usize, SaveError> {
        let mut removed = 0;
        for shard in fs::read_dir(&self.blobs)? {
            let shard = shard?.path();
            if !shard.is_dir() {
                continue;
            }
            for blob in fs::read_dir(&shard)? {
                let blob = blob?.path();
                let name = blob.file_name().and_then(|n| n.to_str()).unwrap_or("");
                if !keep.contains(name) {
                    fs::remove_file(&blob)?;
                    removed += 1;
                }
            }
            let _ = fs::remove_dir(&shard);
        }
        Ok(removed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// SHA-256 of "abc", from FIPS 180-2.
    const ABC: &str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";

    /// A store in a temporary folder.
    fn store() -> Result<(tempfile::TempDir, BlobStore), SaveError> {
        let dir = tempfile::tempdir()?;
        let store = BlobStore::open(dir.path())?;
        Ok((dir, store))
    }

    #[test]
    fn the_hash_is_the_known_one_and_a_second_copy_is_not_written() -> Result<(), SaveError> {
        let (_dir, store) = store()?;
        let first = store.ingest(&mut &b"abc"[..])?;
        assert_eq!(
            first,
            Ingested {
                sha256: ABC.into(),
                size: 3
            }
        );
        assert!(store.contains(ABC));
        let again = store.ingest(&mut &b"abc"[..])?;
        assert_eq!(again, first);
        assert_eq!(
            fs::read_dir(store.scratch())?.count(),
            0,
            "the scratch file is gone"
        );
        assert_eq!(sha256_of(&mut &b"abc"[..])?.sha256, ABC);
        Ok(())
    }

    #[test]
    fn a_blob_that_changed_on_disk_fails_verification() -> Result<(), SaveError> {
        let (_dir, store) = store()?;
        store.ingest(&mut &b"abc"[..])?;
        assert_eq!(store.verify(ABC), Ok(()));
        fs::write(store.path_of(ABC), b"abd")?;
        assert_eq!(store.verify(ABC), Err(SaveError::BlobCorrupt));
        assert_eq!(store.verify(&"0".repeat(64)), Err(SaveError::BlobMissing));
        assert_eq!(store.verify("../../x"), Err(SaveError::BlobMissing));
        Ok(())
    }

    #[test]
    fn retain_deletes_only_what_nobody_uses() -> Result<(), SaveError> {
        let (_dir, store) = store()?;
        let a = store.ingest(&mut &b"abc"[..])?.sha256;
        let b = store.ingest(&mut &b"other"[..])?.sha256;
        let keep: HashSet<String> = [a.clone()].into();
        assert_eq!(store.retain(&keep)?, 1);
        assert!(store.contains(&a));
        assert!(!store.contains(&b));
        Ok(())
    }

    #[test]
    fn a_failing_source_leaves_nothing_behind() -> Result<(), SaveError> {
        /// A reader that fails after some bytes.
        struct Broken(bool);
        impl Read for Broken {
            fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
                if self.0 {
                    return Err(io::Error::other("boom"));
                }
                self.0 = true;
                buf[0] = 1;
                Ok(1)
            }
        }
        let (_dir, store) = store()?;
        assert_eq!(store.ingest(&mut Broken(false)), Err(SaveError::ReadFailed));
        assert_eq!(fs::read_dir(store.scratch())?.count(), 0);
        Ok(())
    }
}
