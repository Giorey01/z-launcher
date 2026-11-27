//! The games of one platform, searchable by digest and, as a fallback, by name.
//!
//! Built from the platform's hash dat files (name, size, CRC32, MD5, SHA1 of each ROM) and its
//! per-field files (genre, developer, publisher, release year), which carry only a CRC32 and are
//! joined to the games by it. A game is found by SHA1 first, then MD5, then CRC32 together with
//! its size (a CRC32 alone collides too often to be trusted).

use std::collections::HashMap;

use super::dat::Dat;
use super::names::{choose, normalize, parse_name, NameMatch, NameParts};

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
    /// Each game's name taken apart, parallel to `entries`.
    parts: Vec<NameParts>,
    /// Position in `entries` by the whole normalised name (the first game of a name keeps it).
    by_full_name: HashMap<String, usize>,
    /// Positions in `entries` by base title (the name without its tags), one per distinct name.
    by_base: HashMap<String, Vec<usize>>,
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
            index.add_name(at, title);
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

    /// Records the name of the game at `at` for the search by name.
    fn add_name(&mut self, at: usize, title: &str) {
        let parts = parse_name(title);
        let full = normalize(title);
        if let std::collections::hash_map::Entry::Vacant(e) = self.by_full_name.entry(full) {
            e.insert(at);
            self.by_base.entry(parts.base.clone()).or_default().push(at);
        }
        self.parts.push(parts);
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

impl Index {
    /// The game a file or folder name means (see [`super::names`]): the whole name first, then
    /// the base title among the entries that share it. `name` has no extension.
    pub fn find_by_name(&self, name: &str) -> NameMatch<&LibretroEntry> {
        if let Some(at) = self.by_full_name.get(&normalize(name)) {
            return NameMatch::Found(&self.entries[*at]);
        }
        let file = parse_name(name);
        let Some(positions) = self
            .by_base
            .get(&file.base)
            .filter(|_| !file.base.is_empty())
        else {
            return NameMatch::NotFound;
        };
        let candidates: Vec<(usize, &NameParts)> =
            positions.iter().map(|&i| (i, &self.parts[i])).collect();
        match choose(&file, &candidates) {
            NameMatch::Found(at) => NameMatch::Found(&self.entries[at]),
            NameMatch::Ambiguous => NameMatch::Ambiguous,
            NameMatch::NotFound => NameMatch::NotFound,
        }
    }

    /// The game any of `names` means, trying them in order: the first single answer wins; else
    /// ambiguous if any name was, else not found.
    pub fn find_by_names(&self, names: &[String]) -> NameMatch<&LibretroEntry> {
        let mut outcome = NameMatch::NotFound;
        for name in names {
            match self.find_by_name(name) {
                found @ NameMatch::Found(_) => return found,
                NameMatch::Ambiguous => outcome = NameMatch::Ambiguous,
                NameMatch::NotFound => {}
            }
        }
        outcome
    }
}
