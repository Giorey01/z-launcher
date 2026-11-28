//! The compact index of one GameTDB dump: a small SQLite file with one row per game, built while
//! the XML is read as a stream, and read back by game id or by name.
//!
//! Like the titledb index it is a copy of public data kept in the cache folder, not part of the
//! library database; the app rebuilds it when the dump is refreshed. Nothing but the rows asked
//! for is ever loaded.
//!
//! A name matches only when it is the title of games that are one game: the releases of a game
//! (the regions, the language versions) share the first three characters of their id, or the
//! developer and the publisher, and are merged into one answer. Titles shared by other games are
//! ambiguous and match nothing. PlayStation 3 serials do not carry a game code, so there every release of a title is
//! the same game.

use std::io::{BufRead, Read, Write};
use std::path::Path;

use flate2::read::ZlibDecoder;
use flate2::write::ZlibEncoder;
use flate2::Compression;
use rusqlite::{params, Connection, OpenFlags};
use zl_media::normalize;

use super::dumps::Dump;
use super::entry::GameTdbEntry;
use super::parse::parse_dump;
use crate::error::MetaError;

/// Schema of the index file.
const SCHEMA: &str = "
CREATE TABLE info (key TEXT PRIMARY KEY, value TEXT NOT NULL) WITHOUT ROWID;
CREATE TABLE games (id TEXT PRIMARY KEY, data BLOB NOT NULL) WITHOUT ROWID;
CREATE TABLE names (key TEXT NOT NULL, id TEXT NOT NULL, PRIMARY KEY (key, id)) WITHOUT ROWID;
";

/// Characters of an id that name the game apart from its release (region, publisher).
const GAME_CODE_LEN: usize = 3;

/// A database failure as the code the callers store.
fn db_error(_: rusqlite::Error) -> MetaError {
    MetaError::Parse("index".into())
}

/// Writes the index of the XML dump read from `xml` to `dest` (through `dest.part`, so a failed
/// build leaves no half index) and stamps it with `fetched_at`, Unix seconds. Returns the number
/// of games indexed.
pub fn build_index(xml: impl BufRead, dest: &Path, fetched_at: i64) -> Result<u32, MetaError> {
    let part = dest.with_extension("sqlite.part");
    let _ = std::fs::remove_file(&part);
    if let Some(dir) = dest.parent() {
        std::fs::create_dir_all(dir).map_err(|_| MetaError::Parse("io".into()))?;
    }
    let built = fill_index(xml, &part, fetched_at);
    match built {
        Ok(count) => {
            std::fs::rename(&part, dest).map_err(|_| MetaError::Parse("io".into()))?;
            Ok(count)
        }
        Err(e) => {
            let _ = std::fs::remove_file(&part);
            Err(e)
        }
    }
}

/// Creates the database at `path` and streams the dump into it in one transaction.
fn fill_index(xml: impl BufRead, path: &Path, fetched_at: i64) -> Result<u32, MetaError> {
    let mut conn = Connection::open(path).map_err(db_error)?;
    conn.execute_batch(SCHEMA).map_err(db_error)?;
    let tx = conn.transaction().map_err(db_error)?;
    let count = {
        let mut game = tx
            .prepare("INSERT OR REPLACE INTO games VALUES (?1, ?2)")
            .map_err(db_error)?;
        let mut name = tx
            .prepare("INSERT OR IGNORE INTO names VALUES (?1, ?2)")
            .map_err(db_error)?;
        parse_dump(xml, &mut |entry| insert(&mut game, &mut name, &entry))?
    };
    let stamp = fetched_at.to_string();
    tx.execute("INSERT INTO info VALUES ('fetched_at', ?1)", params![stamp])
        .map_err(db_error)?;
    tx.commit().map_err(db_error)?;
    Ok(count)
}

/// Adds one game and the comparable form of each of its titles.
fn insert(
    game: &mut rusqlite::Statement<'_>,
    name: &mut rusqlite::Statement<'_>,
    entry: &GameTdbEntry,
) -> Result<(), MetaError> {
    let data = pack(entry)?;
    game.execute(params![entry.id, data]).map_err(db_error)?;
    for title in entry.titles.values() {
        let key = normalize(title);
        if !key.is_empty() {
            name.execute(params![key, entry.id]).map_err(db_error)?;
        }
    }
    Ok(())
}

/// The entry as it is stored: JSON, deflated (the synopses in a dozen languages are most of it).
fn pack(entry: &GameTdbEntry) -> Result<Vec<u8>, MetaError> {
    let json = serde_json::to_vec(entry).map_err(|_| MetaError::Parse("index".into()))?;
    let mut out = ZlibEncoder::new(Vec::new(), Compression::fast());
    out.write_all(&json)
        .map_err(|_| MetaError::Parse("index".into()))?;
    out.finish().map_err(|_| MetaError::Parse("index".into()))
}

/// The entry of a stored blob.
fn unpack(blob: &[u8]) -> Result<GameTdbEntry, MetaError> {
    let mut json = Vec::new();
    ZlibDecoder::new(blob)
        .read_to_end(&mut json)
        .map_err(|_| MetaError::Parse("index".into()))?;
    serde_json::from_slice(&json).map_err(|_| MetaError::Parse("index".into()))
}

/// A GameTDB index opened for reading.
pub struct GameTdbIndex {
    /// The index file.
    conn: Connection,
    /// The dump the index was made from.
    dump: Dump,
    /// When the index was built from the dump, Unix seconds.
    pub fetched_at: i64,
}

impl GameTdbIndex {
    /// Opens the index at `path`; an error when it is missing or is not an index.
    pub fn open(path: &Path, dump: Dump) -> Result<GameTdbIndex, MetaError> {
        let conn = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)
            .map_err(db_error)?;
        let stamp: String = conn
            .query_row("SELECT value FROM info WHERE key = 'fetched_at'", [], |r| {
                r.get(0)
            })
            .map_err(db_error)?;
        let fetched_at = stamp
            .parse()
            .map_err(|_| MetaError::Parse("index".into()))?;
        Ok(GameTdbIndex {
            conn,
            dump,
            fetched_at,
        })
    }

    /// The games whose id is `id`, or starts with it when `id` is shorter than the dump's ids
    /// (a Wii U disc names 4 of the 6 characters).
    fn by_id(&self, id: &str) -> Result<Vec<GameTdbEntry>, MetaError> {
        let like = format!("{}%", id.replace(['%', '_'], ""));
        let mut stmt = self
            .conn
            .prepare_cached("SELECT data FROM games WHERE id = ?1 OR id LIKE ?2")
            .map_err(db_error)?;
        let rows = stmt
            .query_map(params![id, like], |r| r.get::<_, Vec<u8>>(0))
            .map_err(db_error)?;
        let mut out = Vec::new();
        for row in rows {
            out.push(unpack(&row.map_err(db_error)?)?);
        }
        Ok(out)
    }

    /// The games with a title that compares equal to `name`.
    fn by_name(&self, name: &str) -> Result<Vec<GameTdbEntry>, MetaError> {
        let key = normalize(name);
        if key.is_empty() {
            return Ok(Vec::new());
        }
        let mut stmt = self
            .conn
            .prepare_cached("SELECT id FROM names WHERE key = ?1")
            .map_err(db_error)?;
        let ids = stmt
            .query_map(params![key], |r| r.get::<_, String>(0))
            .map_err(db_error)?;
        let mut out = Vec::new();
        for id in ids {
            out.extend(self.by_id(&id.map_err(db_error)?)?);
        }
        Ok(out)
    }

    /// The game for a library entry: by the id its file carries, else by the first of `names`
    /// that is unambiguous. Several releases of one game come back as one merged entry.
    pub fn find(
        &self,
        id: Option<&str>,
        names: &[String],
    ) -> Result<Option<GameTdbEntry>, MetaError> {
        if let Some(found) = id.map(|i| self.by_id(i)).transpose()? {
            if let Some(entry) = self.one_game(found) {
                return Ok(Some(self.with_releases(entry)?));
            }
        }
        for name in names {
            if let Some(entry) = self.one_game(self.by_name(name)?) {
                return Ok(Some(self.with_releases(entry)?));
            }
        }
        Ok(None)
    }

    /// `entry` with what its other releases (the same game in another region or language) add:
    /// a text in a language it lacks, a value it has none of. A PlayStation 3 serial names one
    /// release, so there is nothing to add.
    fn with_releases(&self, mut entry: GameTdbEntry) -> Result<GameTdbEntry, MetaError> {
        if self.dump == Dump::Ps3 || entry.id.chars().count() < GAME_CODE_LEN {
            return Ok(entry);
        }
        let code: String = entry.id.chars().take(GAME_CODE_LEN).collect();
        let mut stmt = self
            .conn
            .prepare_cached("SELECT data FROM games WHERE id LIKE ?1 AND id != ?2 ORDER BY id")
            .map_err(db_error)?;
        let rows = stmt
            .query_map(params![format!("{code}%"), entry.id], |r| {
                r.get::<_, Vec<u8>>(0)
            })
            .map_err(db_error)?;
        for row in rows {
            entry.fill_from(&unpack(&row.map_err(db_error)?)?);
        }
        Ok(entry)
    }

    /// The games merged into one when they are releases of the same game, else `None`.
    fn one_game(&self, mut games: Vec<GameTdbEntry>) -> Option<GameTdbEntry> {
        games.sort_by(|a, b| a.id.cmp(&b.id));
        games.dedup_by(|a, b| a.id == b.id);
        let mut rest = games.into_iter();
        let mut merged = rest.next()?;
        for other in rest {
            if !self.same_game(&merged, &other) {
                return None;
            }
            merged.fill_from(&other);
        }
        Some(merged)
    }

    /// Whether two entries are releases of one game.
    fn same_game(&self, a: &GameTdbEntry, b: &GameTdbEntry) -> bool {
        if self.dump == Dump::Ps3 {
            return true;
        }
        let code = |e: &GameTdbEntry| e.id.chars().take(GAME_CODE_LEN).collect::<String>();
        let maker = |e: &GameTdbEntry| (e.developer.clone(), e.publisher.clone());
        code(a) == code(b) || (a.developer.is_some() && maker(a) == maker(b))
    }
}
