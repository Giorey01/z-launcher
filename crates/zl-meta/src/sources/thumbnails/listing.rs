//! The directory listing of a thumbnails folder: reading the page, and keeping it on disk.
//!
//! The server lists a folder as a plain index page with one link per file. Checking whether a
//! game has an image is reading the folder once, not asking for each game. The names are kept in
//! `<dir>/<system>/<kind>.txt`, one per line, with `<kind>.stamp` holding the Unix time of the
//! download; a copy younger than the refresh period is not asked again, a folder the server does
//! not have is remembered as empty, and an old copy stands in when a download fails.

use std::path::{Path, PathBuf};

use zl_config::thumbnails as cfg;
use zl_net::{HttpClient, HttpError};

use super::naming::folder_url;
use crate::error::MetaError;

/// The percent-escapes of `text` decoded as UTF-8; a malformed escape stays as it is.
fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let hex = bytes
            .get(i + 1..i + 3)
            .and_then(|h| std::str::from_utf8(h).ok())
            .and_then(|h| u8::from_str_radix(h, 16).ok());
        match (bytes[i], hex) {
            (b'%', Some(byte)) => {
                out.push(byte);
                i += 3;
            }
            (byte, _) => {
                out.push(byte);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// `text` with the HTML entities an index page may use for a file name.
fn unescape_html(text: &str) -> String {
    text.replace("&#39;", "'")
        .replace("&quot;", "\"")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&")
}

/// The names (without `.png`) of the images an index page links to, in page order, each once.
pub fn parse_listing(html: &str) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for piece in html.split("href=\"").skip(1) {
        let Some(href) = piece.split('"').next() else {
            continue;
        };
        let Some(file) = href.strip_suffix(".png") else {
            continue;
        };
        if file.is_empty() || file.starts_with('?') || file.starts_with('/') {
            continue;
        }
        let name = percent_decode(&unescape_html(file));
        if !names.contains(&name) {
            names.push(name);
        }
    }
    names
}

/// A listing read through the cache.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listing {
    /// The names, without `.png`; empty when the server has no such folder.
    pub names: Vec<String>,
    /// When the copy used was downloaded, Unix seconds.
    pub fetched_at: i64,
}

/// The listings on disk, refreshed from the network when they are old.
pub struct ListingCache<'a> {
    /// Transport.
    http: &'a dyn HttpClient,
    /// Folder of the cache.
    dir: PathBuf,
    /// The current time, Unix seconds.
    now: i64,
}

impl<'a> ListingCache<'a> {
    /// A cache in `dir` at time `now`.
    pub fn new(http: &'a dyn HttpClient, dir: &Path, now: i64) -> Self {
        Self {
            http,
            dir: dir.to_path_buf(),
            now,
        }
    }

    /// The file of a listing on disk and its stamp file.
    fn files(&self, system: &str, kind: &str) -> (PathBuf, PathBuf) {
        let base = self.dir.join(system);
        (
            base.join(format!("{kind}.txt")),
            base.join(format!("{kind}.stamp")),
        )
    }

    /// The copy on disk, if there is one that reads.
    fn stored(&self, system: &str, kind: &str) -> Option<Listing> {
        let (file, stamp) = self.files(system, kind);
        let fetched_at = std::fs::read_to_string(stamp).ok()?.trim().parse().ok()?;
        let text = std::fs::read_to_string(file).ok()?;
        let names = text.lines().map(str::to_string).collect();
        Some(Listing { names, fetched_at })
    }

    /// Saves `names` with the current time.
    fn store(&self, system: &str, kind: &str, names: &[String]) -> Result<(), MetaError> {
        let (file, stamp) = self.files(system, kind);
        if let Some(parent) = file.parent() {
            std::fs::create_dir_all(parent).map_err(|e| MetaError::Parse(format!("io {e}")))?;
        }
        std::fs::write(&file, names.join("\n"))
            .and_then(|()| std::fs::write(&stamp, self.now.to_string()))
            .map_err(|e| MetaError::Parse(format!("io {e}")))
    }

    /// Downloads and saves a listing.
    fn download(&self, system: &str, kind: &str) -> Result<Listing, MetaError> {
        let names = match self.http.get(&folder_url(system, kind), &[]) {
            Ok(resp) if resp.is_success() => parse_listing(&resp.body),
            Ok(resp) => return Err(MetaError::Network(format!("status {}", resp.status))),
            Err(HttpError::Status(404)) => Vec::new(),
            Err(e) => return Err(MetaError::Network(e.to_string())),
        };
        self.store(system, kind, &names)?;
        Ok(Listing {
            names,
            fetched_at: self.now,
        })
    }

    /// The listing of the folder `kind` of `system`: from disk while it is young, else
    /// downloaded; an old copy stands in when the download fails.
    pub fn fetch(&self, system: &str, kind: &str) -> Result<Listing, MetaError> {
        let stored = self.stored(system, kind);
        if let Some(copy) = &stored {
            if self.now - copy.fetched_at < cfg::THUMBNAILS_REFRESH_SECS {
                return Ok(copy.clone());
            }
        }
        match (self.download(system, kind), stored) {
            (Ok(fresh), _) => Ok(fresh),
            (Err(_), Some(old)) => Ok(old),
            (Err(e), None) => Err(e),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::error::Error;

    use super::*;

    /// The index page of the fixtures gives the decoded names, once each, and no sort links.
    #[test]
    fn parses_the_index_page() -> Result<(), Box<dyn Error>> {
        let html = include_str!("../../../../../fixtures/libretro-thumbnails/listing.html");
        let expected: Vec<String> =
            include_str!("../../../../../fixtures/libretro-thumbnails/listing.txt")
                .lines()
                .map(str::to_string)
                .collect();
        assert_eq!(parse_listing(html), expected);
        assert!(parse_listing("<html></html>").is_empty());
        Ok(())
    }

    /// A malformed escape is kept as written, and multi-byte names decode.
    #[test]
    fn decodes_percent_escapes() {
        assert_eq!(percent_decode("a%20b"), "a b");
        assert_eq!(percent_decode("100%"), "100%");
        assert_eq!(percent_decode("%zz"), "%zz");
        assert_eq!(percent_decode("Pok%C3%A9mon"), "Pokémon");
    }
}
