//! A version of a scope: the records of its files, their digest and the capture that reads them
//! into the blob store (`docs/spec/saves.md` §6).

use ring::digest::{Context, SHA256};

use crate::access::FileAccess;
use crate::blobs::{hex, BlobStore};
use crate::error::SaveError;
use crate::locate::Found;

/// Why a snapshot was taken.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Reason {
    /// The user asked.
    Manual,
    /// A game ended.
    SessionEnd,
    /// The state before a restore.
    BeforeRestore,
    /// Imported from a ZIP or raw files.
    Import,
}

impl Reason {
    /// The spelling stored in the database and shared with Kotlin.
    pub fn as_str(self) -> &'static str {
        match self {
            Reason::Manual => "manual",
            Reason::SessionEnd => "session_end",
            Reason::BeforeRestore => "before_restore",
            Reason::Import => "import",
        }
    }

    /// Reads the stored spelling back.
    pub fn parse(text: &str) -> Option<Reason> {
        match text {
            "manual" => Some(Reason::Manual),
            "session_end" => Some(Reason::SessionEnd),
            "before_restore" => Some(Reason::BeforeRestore),
            "import" => Some(Reason::Import),
            _ => None,
        }
    }
}

/// One file of a snapshot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileRecord {
    /// Path relative to the `dir` of the location, with `/`.
    pub path: String,
    /// Size in bytes, as read.
    pub size: u64,
    /// Lower-case hex SHA-256 of the content.
    pub sha256: String,
    /// Modification time of the file when read, Unix milliseconds.
    pub mtime_ms: i64,
}

/// What a capture read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Capture {
    /// The files, in order of their paths.
    pub files: Vec<FileRecord>,
    /// Digest of the scope (see [`digest_of`]).
    pub digest: String,
    /// Total bytes.
    pub bytes: u64,
}

/// The digest of a set of files: SHA-256 of one line `<path>\t<size>\t<sha256>\n` per file, in
/// order of the bytes of the path. The modification time is left out on purpose.
pub fn digest_of(files: &[FileRecord]) -> String {
    let mut sorted: Vec<&FileRecord> = files.iter().collect();
    sorted.sort_by(|a, b| a.path.as_bytes().cmp(b.path.as_bytes()));
    let mut ctx = Context::new(&SHA256);
    for f in sorted {
        ctx.update(format!("{}\t{}\t{}\n", f.path, f.size, f.sha256).as_bytes());
    }
    hex(ctx.finish().as_ref())
}

/// Reads `found` (files under the absolute folder `root`) into `blobs`: one pass per file that
/// hashes and copies. A file that cannot be read fails the capture (`READ_FAILED`): a snapshot
/// with a missing file would restore into a corrupt save.
pub fn capture(
    access: &dyn FileAccess,
    blobs: &BlobStore,
    root: &str,
    found: &[Found],
) -> Result<Capture, SaveError> {
    let mut files = Vec::with_capacity(found.len());
    let mut bytes = 0;
    for f in found {
        let mut reader = access.open(&format!("{root}/{}", f.rel))?;
        let stored = blobs.ingest(&mut reader)?;
        bytes += stored.size;
        files.push(FileRecord {
            path: f.rel.clone(),
            size: stored.size,
            sha256: stored.sha256,
            mtime_ms: f.mtime_ms,
        });
    }
    let digest = digest_of(&files);
    Ok(Capture {
        files,
        digest,
        bytes,
    })
}

#[cfg(test)]
mod tests {
    use std::error::Error;

    use super::*;
    use crate::access::LocalFs;

    /// A record with a made-up hash.
    fn rec(path: &str, size: u64, sha: &str) -> FileRecord {
        FileRecord {
            path: path.into(),
            size,
            sha256: sha.into(),
            mtime_ms: 5,
        }
    }

    #[test]
    fn the_digest_ignores_order_and_time_but_not_content() {
        let a = rec("a", 1, "x");
        let b = rec("b", 2, "y");
        let base = digest_of(&[a.clone(), b.clone()]);
        assert_eq!(digest_of(&[b.clone(), a.clone()]), base);
        let touched = FileRecord {
            mtime_ms: 999,
            ..a.clone()
        };
        assert_eq!(digest_of(&[touched, b.clone()]), base);
        assert_ne!(digest_of(&[rec("a", 1, "z"), b.clone()]), base);
        assert_ne!(digest_of(&[rec("a", 2, "x"), b.clone()]), base);
        assert_ne!(digest_of(&[rec("c", 1, "x"), b]), base);
        assert_ne!(digest_of(&[]), base);
    }

    #[test]
    fn the_digest_of_a_known_listing_is_stable() {
        // Computed with sha256sum of "a<TAB>1<TAB>x<LF>": pins the format the spec describes.
        assert_eq!(
            digest_of(&[rec("a", 1, "x")]),
            "2acc531bd97562584599386c99e32a5ceafe83915a2611f450289e107d71b011".to_string()
        );
    }

    #[test]
    fn capture_stores_the_content_once_and_fails_on_an_unreadable_file(
    ) -> Result<(), Box<dyn Error>> {
        let dir = tempfile::tempdir()?;
        let root = dir.path().join("saves");
        std::fs::create_dir_all(&root)?;
        std::fs::write(root.join("a.srm"), b"abc")?;
        std::fs::write(root.join("b.srm"), b"abc")?;
        let blobs = BlobStore::open(&dir.path().join("store"))?;
        let found: Vec<Found> = ["a.srm", "b.srm"]
            .iter()
            .map(|n| Found {
                rel: (*n).into(),
                size: 3,
                mtime_ms: 1,
            })
            .collect();
        let root = root.to_string_lossy().into_owned();
        let cap = capture(&LocalFs::new("/s"), &blobs, &root, &found)?;
        assert_eq!(cap.files[0].sha256, cap.files[1].sha256);
        assert_eq!(cap.bytes, 6);
        assert_eq!(cap.digest, digest_of(&cap.files));
        let ghost = [Found {
            rel: "gone.srm".into(),
            size: 1,
            mtime_ms: 1,
        }];
        assert_eq!(
            capture(&LocalFs::new("/s"), &blobs, &root, &ghost),
            Err(SaveError::ReadFailed)
        );
        Ok(())
    }

    #[test]
    fn reasons_round_trip() {
        for r in [
            Reason::Manual,
            Reason::SessionEnd,
            Reason::BeforeRestore,
            Reason::Import,
        ] {
            assert_eq!(Reason::parse(r.as_str()), Some(r));
        }
        assert_eq!(Reason::parse("other"), None);
    }
}
