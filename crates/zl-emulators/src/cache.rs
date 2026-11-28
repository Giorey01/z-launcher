//! What the sources answered last: the latest release of each, its `ETag` and when it was asked,
//! kept in one JSON file so the list opens without the network and a check can be conditional.
//! The file is disposable: a missing or unreadable one is an empty cache.

use std::collections::{BTreeMap, HashSet};
use std::io;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::model::LatestRelease;

/// Format version of the file; a file of another version is dropped. A format fact.
const SCHEMA: u32 = 1;

/// One saved answer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    /// Unix seconds when the source was last asked and agreed (a `304` counts).
    pub checked_at: u64,
    /// The `ETag` the source sent, to ask "has it changed" next time.
    pub etag: Option<String>,
    /// The release the source named.
    pub latest: LatestRelease,
}

/// The saved answers, by the address that was asked.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Cache {
    /// Format version.
    schema: u32,
    /// Unix seconds when a whole check last ended; 0 when none did.
    last_run: u64,
    /// The answers by request address.
    entries: BTreeMap<String, Entry>,
}

impl Cache {
    /// The cache stored at `path`, empty when the file is missing, damaged or of another version.
    pub fn load(path: &Path) -> Self {
        let read = std::fs::read_to_string(path).ok();
        let parsed = read.and_then(|text| serde_json::from_str::<Self>(&text).ok());
        parsed.filter(|c| c.schema == SCHEMA).unwrap_or_default()
    }

    /// Writes the cache to `path` (to a temporary file first, so a crash leaves the old copy).
    pub fn save(&self, path: &Path) -> io::Result<()> {
        let mut stored = self.clone();
        stored.schema = SCHEMA;
        let text = serde_json::to_string(&stored).map_err(io::Error::other)?;
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let tmp = path.with_extension("tmp");
        std::fs::write(&tmp, text)?;
        std::fs::rename(&tmp, path)
    }

    /// The saved answer for the address `url`.
    pub fn get(&self, url: &str) -> Option<&Entry> {
        self.entries.get(url)
    }

    /// Saves the answer of `url`.
    pub fn put(&mut self, url: &str, entry: Entry) {
        self.entries.insert(url.to_string(), entry);
    }

    /// Marks the answer of `url` as confirmed at `now` (the source said "unchanged").
    pub fn touch(&mut self, url: &str, now: u64) {
        if let Some(entry) = self.entries.get_mut(url) {
            entry.checked_at = now;
        }
    }

    /// Forgets the answers of addresses that are not in `used` any more (a source that left the
    /// database).
    pub fn retain_used(&mut self, used: &HashSet<String>) {
        self.entries.retain(|url, _| used.contains(url));
    }

    /// Records that a whole check ended at `now`.
    pub fn finish_run(&mut self, now: u64) {
        self.last_run = now;
    }

    /// Whether the last whole check is at least `interval` seconds old (or there was none).
    pub fn is_due(&self, now: u64, interval: u64) -> bool {
        self.last_run == 0 || now.saturating_sub(self.last_run) >= interval
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A release to store.
    fn release(tag: &str) -> LatestRelease {
        LatestRelease {
            tag: tag.to_string(),
            version: tag.to_string(),
            published: None,
            changelog: None,
            asset_name: "a.apk".to_string(),
            download_url: "https://example.org/a.apk".to_string(),
            size: Some(10),
            sha256: None,
        }
    }

    #[test]
    fn what_is_saved_comes_back() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("c.json");
        let mut cache = Cache::default();
        cache.put(
            "u",
            Entry {
                checked_at: 5,
                etag: Some("e".into()),
                latest: release("v1"),
            },
        );
        cache.finish_run(9);
        cache.save(&path)?;
        assert_eq!(Cache::load(&path), {
            let mut expected = cache.clone();
            expected.schema = SCHEMA;
            expected
        });
        Ok(())
    }

    #[test]
    fn a_missing_or_damaged_file_is_an_empty_cache() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("c.json");
        assert_eq!(Cache::load(&path), Cache::default());
        std::fs::write(&path, "{ not json")?;
        assert_eq!(Cache::load(&path), Cache::default());
        std::fs::write(&path, r#"{"schema":99,"last_run":1,"entries":{}}"#)?;
        assert_eq!(Cache::load(&path).last_run, 0);
        Ok(())
    }

    #[test]
    fn a_check_is_due_after_the_interval() {
        let mut cache = Cache::default();
        assert!(cache.is_due(1000, 100));
        cache.finish_run(1000);
        assert!(!cache.is_due(1050, 100));
        assert!(cache.is_due(1100, 100));
    }

    #[test]
    fn answers_of_sources_that_left_the_database_are_forgotten() {
        let mut cache = Cache::default();
        let entry = |t: &str| Entry {
            checked_at: 1,
            etag: None,
            latest: release(t),
        };
        cache.put("keep", entry("a"));
        cache.put("drop", entry("b"));
        cache.retain_used(&HashSet::from(["keep".to_string()]));
        assert!(cache.get("keep").is_some());
        assert!(cache.get("drop").is_none());
    }
}
