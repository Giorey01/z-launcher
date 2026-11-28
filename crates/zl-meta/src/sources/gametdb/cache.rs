//! The GameTDB dumps on disk: a zip is downloaded once per platform family, turned into a compact
//! index (`index.rs`) while its XML is read as a stream, and then deleted. The index is trusted
//! for the refresh period; after it the dump is downloaded again, and a failed download leaves
//! the old index in use. Only the dumps of platforms the library has are ever asked for.

use std::io::BufReader;
use std::path::{Path, PathBuf};

use zl_config::gametdb as cfg;
use zl_config::media::HTTP_USER_AGENT;
use zl_net::{HttpClient, HttpError};

use super::dumps::Dump;
use super::index::{build_index, GameTdbIndex};
use crate::error::MetaError;

/// The dumps kept in a folder, refreshed through `http`.
pub struct GameTdbCache<'a> {
    /// Transport.
    http: &'a dyn HttpClient,
    /// Folder of the cache.
    dir: PathBuf,
    /// The current time, Unix seconds.
    now: i64,
}

impl<'a> GameTdbCache<'a> {
    /// A cache in `dir` at time `now`.
    pub fn new(http: &'a dyn HttpClient, dir: &Path, now: i64) -> Self {
        Self {
            http,
            dir: dir.to_path_buf(),
            now,
        }
    }

    /// The index file of a dump.
    fn index_path(&self, dump: Dump) -> PathBuf {
        self.dir.join(format!("{}.sqlite", dump.stem()))
    }

    /// The index on disk of `dump` when it reads.
    fn stored(&self, dump: Dump) -> Option<GameTdbIndex> {
        GameTdbIndex::open(&self.index_path(dump), dump).ok()
    }

    /// Downloads the zip of `dump`, builds its index and deletes the download.
    fn download(&self, dump: Dump) -> Result<GameTdbIndex, MetaError> {
        let zip_path = self.dir.join(format!("{}.zip", dump.stem()));
        let headers = [("User-Agent", HTTP_USER_AGENT)];
        self.http
            .get_to_file(&dump.url(), &zip_path, &headers)
            .map_err(|e| match e {
                HttpError::Status(404) => MetaError::NotFound,
                other => MetaError::Network(other.to_string()),
            })?;
        let built = self.build_from_zip(dump, &zip_path);
        let _ = std::fs::remove_file(&zip_path);
        built?;
        GameTdbIndex::open(&self.index_path(dump), dump)
    }

    /// Reads the XML inside the zip as a stream into the index of `dump`.
    fn build_from_zip(&self, dump: Dump, zip_path: &Path) -> Result<u32, MetaError> {
        let parse = |_| MetaError::Parse("zip".into());
        let file = std::fs::File::open(zip_path).map_err(|_| MetaError::Parse("io".into()))?;
        let mut archive = zip::ZipArchive::new(BufReader::new(file)).map_err(parse)?;
        let name = format!("{}.xml", dump.stem());
        let entry = archive.by_name(&name).map_err(parse)?;
        build_index(BufReader::new(entry), &self.index_path(dump), self.now)
    }

    /// When the index of `dump` on disk was built, `None` when there is none; nothing is
    /// downloaded.
    pub fn fetched_at(&self, dump: Dump) -> Option<i64> {
        self.stored(dump).map(|index| index.fetched_at)
    }

    /// The index of `dump`: from disk while it is young, else downloaded; an old index stands in
    /// when the download fails.
    pub fn index_for(&self, dump: Dump) -> Result<GameTdbIndex, MetaError> {
        match self.stored(dump) {
            Some(index) if self.now - index.fetched_at < cfg::GAMETDB_REFRESH_SECS => Ok(index),
            old => match (self.download(dump), old) {
                (Ok(fresh), _) => Ok(fresh),
                (Err(_), Some(old)) => Ok(old),
                (Err(e), None) => Err(e),
            },
        }
    }
}
