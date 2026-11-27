//! libretro-database as an offline metadata source: games are recognised by the digest of their
//! ROM files; only a game no digest matches (a compressed or encrypted dump) is looked for by
//! the name of its file, and only when that is unambiguous. They get the catalogue name, year,
//! developer, publisher and genre. The data (CC-BY-SA-4.0, see `NOTICE`) is downloaded once per platform and kept on disk.
//!
//! `dat` reads the files, `systems` says which files belong to a platform, `cache` fetches and
//! stores them, `index` finds a game by digest, or by name (`names`) when no digest matches.
//! [`LibretroDb::index_for`] ties them together.

pub mod cache;
pub mod dat;
pub mod index;
pub mod names;
pub mod systems;

use std::path::Path;

use zl_net::HttpClient;

pub use cache::DatCache;
pub use index::{Index, LibretroEntry, RomKey};
pub use names::NameMatch;
pub use systems::system_of;

use crate::error::MetaError;

/// The source: a way to get the [`Index`] of a platform.
pub struct LibretroDb<'a> {
    /// The dat files on disk, refreshed through the network.
    cache: DatCache<'a>,
}

impl<'a> LibretroDb<'a> {
    /// A source that keeps its files in `cache_dir`, at time `now` (Unix seconds).
    pub fn new(http: &'a dyn HttpClient, cache_dir: &Path, now: i64) -> Self {
        Self {
            cache: DatCache::new(http, cache_dir, now),
        }
    }

    /// The index of `platform` (canonical id). `Ok(None)` when libretro-database does not cover
    /// the platform, or has none of its files; an error when a file cannot be had at all (offline
    /// with nothing on disk), so the caller does not take it for "no match".
    pub fn index_for(&self, platform: &str) -> Result<Option<Index>, MetaError> {
        let Some(system) = system_of(platform) else {
            return Ok(None);
        };
        let mut oldest = i64::MAX;
        let mut hash_dats = Vec::new();
        for path in system.hash_dats {
            let fetched = self.cache.fetch(path)?;
            oldest = oldest.min(fetched.fetched_at);
            hash_dats.extend(fetched.dat);
        }
        if hash_dats.is_empty() {
            return Ok(None);
        }
        let mut field_dats = Vec::new();
        if !system.field_name.is_empty() {
            for folder in systems::FIELD_FOLDERS {
                let fetched = self
                    .cache
                    .fetch(&format!("metadat/{folder}/{}", system.field_name))?;
                oldest = oldest.min(fetched.fetched_at);
                field_dats.extend(fetched.dat.map(|d| (folder, d)));
            }
        }
        Ok(Some(Index::build(&hash_dats, &field_dats, oldest)))
    }
}
