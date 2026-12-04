//! Which version of a scope is the one the emulator holds now (`docs/spec/saves.md` §10): the
//! "active" save. A version is active when its files are those of the scope now, by path, size
//! and modification time. A restore writes each file back with the time it had in the version,
//! so the version restored is the active one; a save made since makes none active. Comparing
//! times instead of contents spares reading every file at every opening.

use zl_db::{SnapshotFile, SnapshotRow};
use zl_saves::Found;

use crate::error::CoreError;
use crate::Service;

/// How far apart two modification times of the same file may be: FAT and exFAT, where many
/// emulators keep their saves, store them to the two seconds.
const MTIME_SLACK_MS: i64 = 2000;

/// Whether the files of a version (`then`) are the files found now (`now`).
fn same_files(now: &[Found], then: &[SnapshotFile]) -> bool {
    if now.len() != then.len() {
        return false;
    }
    let mut now: Vec<&Found> = now.iter().collect();
    now.sort_by(|a, b| a.rel.cmp(&b.rel));
    let mut then: Vec<&SnapshotFile> = then.iter().collect();
    then.sort_by(|a, b| a.path.cmp(&b.path));
    now.iter().zip(then).all(|(n, t)| {
        n.rel == t.path
            && i64::try_from(n.size).is_ok_and(|s| s == t.size)
            && (n.mtime_ms - t.mtime_ms).abs() <= MTIME_SLACK_MS
    })
}

impl Service {
    /// The newest of `rows` (newest first) whose files are `now`; `None` when the scope is empty or
    /// holds a save the vault has no copy of.
    pub(crate) fn active_version(
        &self,
        now: &[Found],
        rows: &[SnapshotRow],
    ) -> Result<Option<i64>, CoreError> {
        if now.is_empty() {
            return Ok(None);
        }
        let bytes: u64 = now.iter().map(|f| f.size).sum();
        let db = self.db();
        for row in rows {
            // The totals rule most versions out without reading their files.
            let count = i64::try_from(now.len()).unwrap_or(i64::MAX);
            if row.file_count != count || u64::try_from(row.size).ok() != Some(bytes) {
                continue;
            }
            if same_files(now, &db.snapshot_files(row.id)?) {
                return Ok(Some(row.id));
            }
        }
        Ok(None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A file found now.
    fn found(rel: &str, size: u64, mtime_ms: i64) -> Found {
        Found {
            rel: rel.into(),
            size,
            mtime_ms,
        }
    }

    /// A file of a version.
    fn kept(path: &str, size: i64, mtime_ms: i64) -> SnapshotFile {
        SnapshotFile {
            path: path.into(),
            size,
            sha256: String::new(),
            mtime_ms,
        }
    }

    #[test]
    fn files_match_by_path_size_and_time_within_the_slack_of_fat() {
        let now = [found("b", 2, 10_000), found("a", 1, 5_000)];
        let then = [kept("a", 1, 4_000), kept("b", 2, 11_500)];
        assert!(same_files(&now, &then));
        assert!(!same_files(
            &now,
            &[kept("a", 1, 4_000), kept("b", 2, 13_000)]
        ));
        assert!(!same_files(
            &now,
            &[kept("a", 1, 5_000), kept("b", 3, 10_000)]
        ));
        assert!(!same_files(
            &now,
            &[kept("a", 1, 5_000), kept("c", 2, 10_000)]
        ));
        assert!(!same_files(&now, &[kept("a", 1, 5_000)]));
    }
}
