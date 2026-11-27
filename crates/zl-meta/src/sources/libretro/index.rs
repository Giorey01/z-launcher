//! The games of one platform, searchable by digest.
//!
//! Built from the platform's hash dat files (name, size, CRC32, MD5, SHA1 of each ROM) and its
//! per-field files (genre, developer, publisher, release year), which carry only a CRC32 and are
//! joined to the games by it. A game is found by SHA1 first, then MD5, then CRC32 together with
//! its size (a CRC32 alone collides too often to be trusted).

use std::collections::HashMap;

use super::dat::Dat;

/// What libretro-database knows about a game.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LibretroEntry {
    /// The name of the game in the catalogue, with its region tags (`Tetris (World)`).
    pub title: String,
    /// Release year (`1989`).
    pub year: Option<String>,
    /// Developer.
    pub developer: Option<String>,
    /// Publisher.
    pub publisher: Option<String>,
    /// Genre.
    pub genre: Option<String>,
}

/// The digests of one file (or archive entry) of a library game.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RomKey {
    /// SHA1, lower-case hex.
    pub sha1: Option<String>,
    /// MD5, lower-case hex.
    pub md5: Option<String>,
    /// CRC32, lower-case hex.
    pub crc32: Option<String>,
    /// Size in bytes; 0 when unknown.
    pub size: u64,
}

/// The games of one platform.
#[derive(Debug, Default)]
pub struct Index {
    /// The games.
    entries: Vec<LibretroEntry>,
    /// Position in `entries` by SHA1.
    by_sha1: HashMap<String, usize>,
    /// Position in `entries` by MD5.
    by_md5: HashMap<String, usize>,
    /// Position in `entries` by CRC32 and size.
    by_crc_size: HashMap<(String, u64), usize>,
    /// When the oldest of the files it was built from was downloaded, Unix seconds.
    pub fetched_at: i64,
}

/// For each CRC32 the value of one field.
type FieldMap = HashMap<String, String>;

/// The value of `key` per CRC32 in a per-field dat file.
fn field_map(dat: &Dat, key: &str) -> FieldMap {
    let mut map = FieldMap::new();
    for game in &dat.games {
        let Some(value) = game.field(key).filter(|v| !v.is_empty()) else {
            continue;
        };
        for crc in game.roms.iter().filter_map(|r| r.crc.as_ref()) {
            map.entry(crc.clone()).or_insert_with(|| value.to_string());
        }
    }
    map
}

/// The first value any of `crcs` has in `map`.
fn lookup(map: &FieldMap, crcs: &[&String]) -> Option<String> {
    crcs.iter().find_map(|crc| map.get(*crc)).cloned()
}

impl Index {
    /// Builds the index from the platform's hash dats and per-field dats (as `(folder, file)`
    /// with the folders of [`super::systems::FIELD_FOLDERS`]).
    pub fn build(hash_dats: &[Dat], field_dats: &[(&str, Dat)], fetched_at: i64) -> Index {
        let fields: HashMap<&str, FieldMap> = field_dats
            .iter()
            .map(|(folder, dat)| (*folder, field_map(dat, folder)))
            .collect();
        let empty = FieldMap::new();
        let get = |name: &str| fields.get(name).unwrap_or(&empty);
        let mut index = Index {
            fetched_at,
            ..Index::default()
        };
        for game in hash_dats.iter().flat_map(|d| &d.games) {
            let crcs: Vec<&String> = game.roms.iter().filter_map(|r| r.crc.as_ref()).collect();
            let name = game.field("name").or_else(|| game.field("description"));
            let Some(title) = name.filter(|n| !n.is_empty()) else {
                continue;
            };
            let at = index.entries.len();
            index.entries.push(LibretroEntry {
                title: title.to_string(),
                year: lookup(get("releaseyear"), &crcs),
                developer: lookup(get("developer"), &crcs),
                publisher: lookup(get("publisher"), &crcs),
                genre: lookup(get("genre"), &crcs),
            });
            for rom in &game.roms {
                index.add_rom(at, rom.sha1.as_ref(), rom.md5.as_ref());
                if let (Some(crc), Some(size)) = (&rom.crc, rom.size) {
                    index.by_crc_size.entry((crc.clone(), size)).or_insert(at);
                }
            }
        }
        index
    }

    /// Records the SHA1 and MD5 of a ROM of the game at `at`; the first game to claim a digest
    /// keeps it.
    fn add_rom(&mut self, at: usize, sha1: Option<&String>, md5: Option<&String>) {
        if let Some(sha1) = sha1 {
            self.by_sha1.entry(sha1.clone()).or_insert(at);
        }
        if let Some(md5) = md5 {
            self.by_md5.entry(md5.clone()).or_insert(at);
        }
    }

    /// How many games the index holds.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether the index holds no game.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// The game one file matches: SHA1, then MD5, then CRC32 with size.
    fn find_one(&self, key: &RomKey) -> Option<&LibretroEntry> {
        let at = key
            .sha1
            .as_ref()
            .and_then(|h| self.by_sha1.get(h))
            .or_else(|| key.md5.as_ref().and_then(|h| self.by_md5.get(h)))
            .or_else(|| {
                let crc = key.crc32.clone()?;
                (key.size > 0)
                    .then(|| self.by_crc_size.get(&(crc, key.size)))
                    .flatten()
            })?;
        self.entries.get(*at)
    }

    /// The game any of the files of a library game matches, trying the files in order.
    pub fn find(&self, keys: &[RomKey]) -> Option<&LibretroEntry> {
        keys.iter().find_map(|key| self.find_one(key))
    }
}
