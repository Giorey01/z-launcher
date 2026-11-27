//! Downloaded dat files kept on disk, and when they are fetched again.
//!
//! A file `<dir>/<path>.dat` is written together with `<path>.dat.stamp`, the Unix time of the
//! download. While the stamp is younger than the refresh period the file is read from disk and
//! nothing is asked of the network. A file the server does not have (404) is remembered as an
//! empty file, so it is not asked again before the period ends. A file that fails to download is
//! replaced by its older copy when there is one; a file that does not parse is never saved.

use std::path::{Path, PathBuf};

use zl_config::libretro as cfg;
use zl_net::{HttpClient, HttpError};

use super::dat::{parse_dat, Dat};
use crate::error::MetaError;

/// A dat file read through the cache.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fetched {
    /// The parsed file; `None` when libretro-database does not have it.
    pub dat: Option<Dat>,
    /// When the copy used was downloaded, Unix seconds.
    pub fetched_at: i64,
}

/// The dat files on disk, refreshed from the network when they are old.
pub struct DatCache<'a> {
    /// Transport.
    http: &'a dyn HttpClient,
    /// Folder of the cache.
    dir: PathBuf,
    /// The current time, Unix seconds.
    now: i64,
}

/// `text` with every byte outside the unreserved characters of a URL path as `%XX`.
fn encode_path(text: &str) -> String {
    let mut out = String::new();
    for byte in text.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' | b'/' => {
                out.push(char::from(byte));
            }
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

/// The address of the dat file at `path` (relative to the repository root, no extension).
pub fn dat_url(path: &str) -> String {
    format!("{}/{}.dat", cfg::LIBRETRO_RAW_BASE, encode_path(path))
}

impl<'a> DatCache<'a> {
    /// A cache in `dir` at time `now`.
    pub fn new(http: &'a dyn HttpClient, dir: &Path, now: i64) -> Self {
        Self {
            http,
            dir: dir.to_path_buf(),
            now,
        }
    }

    /// The file on disk of `path`, and its stamp file.
    fn files(&self, path: &str) -> (PathBuf, PathBuf) {
        let file = self.dir.join(format!("{path}.dat"));
        let stamp = self.dir.join(format!("{path}.dat.stamp"));
        (file, stamp)
    }

    /// The copy on disk of `path` and when it was downloaded, if there is one that reads.
    fn stored(&self, path: &str) -> Option<Fetched> {
        let (file, stamp) = self.files(path);
        let fetched_at = std::fs::read_to_string(stamp).ok()?.trim().parse().ok()?;
        let text = std::fs::read_to_string(file).ok()?;
        if text.is_empty() {
            return Some(Fetched {
                dat: None,
                fetched_at,
            });
        }
        let dat = parse_dat(&text).ok()?;
        Some(Fetched {
            dat: Some(dat),
            fetched_at,
        })
    }

    /// Saves `text` (empty for "the server has no such file") with the current time.
    fn store(&self, path: &str, text: &str) -> Result<(), MetaError> {
        let (file, stamp) = self.files(path);
        if let Some(parent) = file.parent() {
            std::fs::create_dir_all(parent).map_err(|e| MetaError::Parse(format!("io {e}")))?;
        }
        let part = file.with_extension("dat.part");
        std::fs::write(&part, text)
            .and_then(|()| std::fs::rename(&part, &file))
            .and_then(|()| std::fs::write(&stamp, self.now.to_string()))
            .map_err(|e| MetaError::Parse(format!("io {e}")))
    }

    /// Downloads, checks and saves `path`.
    fn download(&self, path: &str) -> Result<Fetched, MetaError> {
        match self.http.get_bytes(&dat_url(path), &[]) {
            Ok(bytes) => {
                let text = String::from_utf8_lossy(&bytes).into_owned();
                let dat = parse_dat(&text).map_err(|e| MetaError::Parse(e.code().into()))?;
                self.store(path, &text)?;
                Ok(Fetched {
                    dat: Some(dat),
                    fetched_at: self.now,
                })
            }
            Err(HttpError::Status(404)) => {
                self.store(path, "")?;
                Ok(Fetched {
                    dat: None,
                    fetched_at: self.now,
                })
            }
            Err(e) => Err(MetaError::Network(e.to_string())),
        }
    }

    /// The dat file at `path` (relative to the repository root, without `.dat`): from disk while
    /// it is young, else downloaded; an old copy stands in when the download fails.
    pub fn fetch(&self, path: &str) -> Result<Fetched, MetaError> {
        let stored = self.stored(path);
        if let Some(copy) = &stored {
            if self.now - copy.fetched_at < cfg::LIBRETRO_REFRESH_SECS {
                return Ok(copy.clone());
            }
        }
        match (self.download(path), stored) {
            (Ok(fresh), _) => Ok(fresh),
            (Err(_), Some(old)) => Ok(old),
            (Err(e), None) => Err(e),
        }
    }
}
