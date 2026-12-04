//! A [`FileAccess`] that remembers the folders it listed and the entries it looked up, for a
//! search over many games: each folder is read once, however many games are matched against it.

use std::collections::HashMap;
use std::io::Read;
use std::sync::{Mutex, PoisonError};

use crate::access::{AccessError, AccessState, Entry, FileAccess};

/// What a path answered to `stat`.
type Looked = Result<Option<Entry>, AccessError>;

/// Remembers the answers of `inner`. It lives for one search: nothing is invalidated.
pub struct CachedAccess<'a> {
    /// The access that really reads.
    inner: &'a dyn FileAccess,
    /// Folders already listed.
    lists: Mutex<HashMap<String, Result<Vec<Entry>, AccessError>>>,
    /// Paths already looked up.
    stats: Mutex<HashMap<String, Looked>>,
}

impl<'a> CachedAccess<'a> {
    /// An empty memory over `inner`.
    pub fn new(inner: &'a dyn FileAccess) -> Self {
        CachedAccess {
            inner,
            lists: Mutex::default(),
            stats: Mutex::default(),
        }
    }
}

impl FileAccess for CachedAccess<'_> {
    /// Asks the inner access.
    fn state(&self) -> AccessState {
        self.inner.state()
    }

    /// Lists a folder once.
    fn list(&self, dir: &str) -> Result<Vec<Entry>, AccessError> {
        let mut seen = self.lists.lock().unwrap_or_else(PoisonError::into_inner);
        seen.entry(dir.to_string())
            .or_insert_with(|| self.inner.list(dir))
            .clone()
    }

    /// Looks a path up once.
    fn stat(&self, path: &str) -> Looked {
        let mut seen = self.stats.lock().unwrap_or_else(PoisonError::into_inner);
        seen.entry(path.to_string())
            .or_insert_with(|| self.inner.stat(path))
            .clone()
    }

    /// Opens through the inner access.
    fn open(&self, path: &str) -> Result<Box<dyn Read + Send>, AccessError> {
        self.inner.open(path)
    }

    /// Writes through the inner access.
    fn write(&self, path: &str, source: &mut dyn Read, mtime_ms: i64) -> Result<u64, AccessError> {
        self.inner.write(path, source, mtime_ms)
    }

    /// Removes through the inner access.
    fn remove(&self, path: &str) -> Result<(), AccessError> {
        self.inner.remove(path)
    }
}
