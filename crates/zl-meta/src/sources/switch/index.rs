//! The compact index of a titledb language file: a small SQLite file with one row per base game,
//! built while the big JSON file is read as a stream, and read back by title id or by name.
//!
//! The index is a separate file in the cache folder, not part of the library database: it is a
//! copy of public data that the app rebuilds when the catalogue is refreshed. Descriptions stay
//! on disk; only the names and ids are loaded to match by name.

use std::path::Path;

use rusqlite::{params, Connection, OpenFlags};

use super::titledb::{read_games, SwitchGame};
use crate::error::MetaError;
use crate::matching::{Matcher, MatcherOptions};

/// Separator of the list columns (genres, screenshots); no address or genre holds a newline.
const LIST_SEPARATOR: &str = "\n";

/// Schema of the index file.
const SCHEMA: &str = "
CREATE TABLE info (key TEXT PRIMARY KEY, value TEXT NOT NULL) WITHOUT ROWID;
CREATE TABLE games (
    title_id TEXT PRIMARY KEY,
    title TEXT NOT NULL,
    publisher TEXT,
    developer TEXT,
    released TEXT,
    genres TEXT NOT NULL,
    players INTEGER,
    description TEXT,
    icon TEXT,
    banner TEXT,
    screenshots TEXT NOT NULL
) WITHOUT ROWID;
";

/// A database failure as the code the callers store.
fn db_error(_: rusqlite::Error) -> MetaError {
    MetaError::Parse("index".into())
}

/// A list column as the items it holds.
fn items_of(text: String) -> Vec<String> {
    text.split(LIST_SEPARATOR)
        .filter(|item| !item.is_empty())
        .map(str::to_string)
        .collect()
}

/// Writes the index of the language file `json` to `dest` (through `dest.part`, so a failed
/// build leaves no half index) and stamps it with `fetched_at`, Unix seconds. Returns the number
/// of base games indexed.
pub fn build_index(json: &Path, dest: &Path, fetched_at: i64) -> Result<usize, MetaError> {
    let part = dest.with_extension("sqlite.part");
    let _ = std::fs::remove_file(&part);
    if let Some(dir) = dest.parent() {
        std::fs::create_dir_all(dir).map_err(|_| MetaError::Parse("io".into()))?;
    }
    let result = fill_index(json, &part, fetched_at);
    match result {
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

/// Creates the database at `path` and streams `json` into it in one transaction.
fn fill_index(json: &Path, path: &Path, fetched_at: i64) -> Result<usize, MetaError> {
    let mut conn = Connection::open(path).map_err(db_error)?;
    conn.execute_batch(SCHEMA).map_err(db_error)?;
    let tx = conn.transaction().map_err(db_error)?;
    let file = std::fs::File::open(json).map_err(|_| MetaError::Parse("io".into()))?;
    let count = {
        let mut insert = tx
            .prepare(
                "INSERT OR REPLACE INTO games VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            )
            .map_err(db_error)?;
        read_games(std::io::BufReader::new(file), |g| {
            insert
                .execute(params![
                    g.title_id,
                    g.title,
                    g.publisher,
                    g.developer,
                    g.released,
                    g.genres.join(LIST_SEPARATOR),
                    g.players,
                    g.description,
                    g.icon,
                    g.banner,
                    g.screenshots.join(LIST_SEPARATOR),
                ])
                .map(|_| ())
                .map_err(db_error)
        })?
    };
    tx.execute(
        "INSERT INTO info VALUES ('fetched_at', ?1)",
        params![fetched_at.to_string()],
    )
    .map_err(db_error)?;
    tx.commit().map_err(db_error)?;
    Ok(count)
}

/// A titledb index opened for reading, with the matcher of its names.
pub struct SwitchIndex {
    /// The index file.
    conn: Connection,
    /// When the index was built from the catalogue, Unix seconds.
    pub fetched_at: i64,
    /// The base games by name; the item is the title id.
    names: Matcher<(String, bool)>,
}

impl SwitchIndex {
    /// Opens the index at `path`; an error when it is missing or is not an index.
    pub fn open(path: &Path) -> Result<SwitchIndex, MetaError> {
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
        let names = load_names(&conn)?;
        Ok(SwitchIndex {
            conn,
            fetched_at,
            names,
        })
    }

    /// Number of distinct names indexed.
    pub fn name_count(&self) -> usize {
        self.names.len()
    }

    /// The base game with this title id.
    pub fn by_id(&self, title_id: &str) -> Result<Option<SwitchGame>, MetaError> {
        let mut stmt = self
            .conn
            .prepare_cached(
                "SELECT title_id, title, publisher, developer, released, genres, players,
                        description, icon, banner, screenshots
                 FROM games WHERE title_id = ?1",
            )
            .map_err(db_error)?;
        let mut rows = stmt
            .query_map(params![title_id.to_ascii_uppercase()], game_from_row)
            .map_err(db_error)?;
        rows.next().transpose().map_err(db_error)
    }

    /// The game for a library entry: by the title id the files name, else by the first of
    /// `names` the catalogue knows.
    pub fn find(
        &self,
        title_id: Option<&str>,
        names: &[String],
    ) -> Result<Option<SwitchGame>, MetaError> {
        if let Some(game) = title_id.map(|id| self.by_id(id)).transpose()?.flatten() {
            return Ok(Some(game));
        }
        for name in names {
            if let Some((id, _)) = self.names.find(name) {
                return self.by_id(id);
            }
        }
        Ok(None)
    }
}

/// The matcher of the names of the index; of two games with one name, the one with a banner.
fn load_names(conn: &Connection) -> Result<Matcher<(String, bool)>, MetaError> {
    let mut stmt = conn
        .prepare("SELECT title, title_id, banner IS NOT NULL FROM games")
        .map_err(db_error)?;
    let rows = stmt
        .query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                (r.get::<_, String>(1)?, r.get::<_, bool>(2)?),
            ))
        })
        .map_err(db_error)?;
    let items = rows.collect::<Result<Vec<_>, _>>().map_err(db_error)?;
    Ok(Matcher::new(
        items,
        |new, old| new.1 && !old.1,
        MatcherOptions::default(),
    ))
}

/// A game from a row selected in the order of the schema.
fn game_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<SwitchGame> {
    Ok(SwitchGame {
        title_id: row.get(0)?,
        title: row.get(1)?,
        publisher: row.get(2)?,
        developer: row.get(3)?,
        released: row.get(4)?,
        genres: items_of(row.get(5)?),
        players: row.get(6)?,
        description: row.get(7)?,
        icon: row.get(8)?,
        banner: row.get(9)?,
        screenshots: items_of(row.get(10)?),
    })
}
