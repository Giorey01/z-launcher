//! The titledb catalogue on disk: the language file is downloaded once, turned into a compact
//! index (`index.rs`) while it is read as a stream, and then deleted. The index is trusted for
//! the refresh period; after it the file is downloaded again, and a failed download leaves the
//! old index in use.

use std::path::{Path, PathBuf};

use zl_config::switch as cfg;
use zl_net::{HttpClient, HttpError};

use super::index::{build_index, SwitchIndex};
use crate::error::MetaError;

/// The titledb file of an app language (ISO 639-1, any case): its own, else the English one.
pub fn file_for_language(language: &str) -> &'static str {
    let wanted = language.trim().to_ascii_lowercase();
    cfg::TITLEDB_LANGUAGE_FILES
        .iter()
        .find(|(code, _)| *code == wanted)
        .map_or(cfg::TITLEDB_DEFAULT_FILE, |(_, file)| file)
}

/// The address of a titledb file.
pub fn file_url(file: &str) -> String {
    format!("{}/{}", cfg::TITLEDB_RAW_BASE, file)
}

/// The catalogue kept in a folder, refreshed through `http`.
pub struct TitledbCache<'a> {
    /// Transport.
    http: &'a dyn HttpClient,
    /// Folder of the cache.
    dir: PathBuf,
    /// The current time, Unix seconds.
    now: i64,
}

impl<'a> TitledbCache<'a> {
    /// A cache in `dir` at time `now`.
    pub fn new(http: &'a dyn HttpClient, dir: &Path, now: i64) -> Self {
        Self {
            http,
            dir: dir.to_path_buf(),
            now,
        }
    }

    /// The index file of a titledb file.
    fn index_path(&self, file: &str) -> PathBuf {
        self.dir.join(format!("{file}.sqlite"))
    }

    /// The index on disk of `file` when it reads.
    fn stored(&self, file: &str) -> Option<SwitchIndex> {
        SwitchIndex::open(&self.index_path(file)).ok()
    }

    /// Downloads `file`, builds its index and deletes the download.
    fn download(&self, file: &str) -> Result<SwitchIndex, MetaError> {
        let raw = self.dir.join(file);
        self.http
            .get_to_file(&file_url(file), &raw, &[])
            .map_err(|e| match e {
                HttpError::Status(404) => MetaError::NotFound,
                other => MetaError::Network(other.to_string()),
            })?;
        let built = build_index(&raw, &self.index_path(file), self.now);
        let _ = std::fs::remove_file(&raw);
        built?;
        SwitchIndex::open(&self.index_path(file))
    }

    /// The index of `file`: from disk while it is young, else downloaded; an old index stands
    /// in when the download fails.
    fn fetch(&self, file: &str) -> Result<SwitchIndex, MetaError> {
        match self.stored(file) {
            Some(index) if self.now - index.fetched_at < cfg::TITLEDB_REFRESH_SECS => Ok(index),
            old => match (self.download(file), old) {
                (Ok(fresh), _) => Ok(fresh),
                (Err(_), Some(old)) => Ok(old),
                (Err(e), None) => Err(e),
            },
        }
    }

    /// The index for an app language: its own file, else the English one when the language's
    /// file does not exist or cannot be read.
    pub fn index_for(&self, language: &str) -> Result<SwitchIndex, MetaError> {
        let file = file_for_language(language);
        match self.fetch(file) {
            Err(MetaError::NotFound | MetaError::Parse(_)) if file != cfg::TITLEDB_DEFAULT_FILE => {
                self.fetch(cfg::TITLEDB_DEFAULT_FILE)
            }
            other => other,
        }
    }
}
