//! Versioned schema migrations: a numbered list of SQL steps, each applied in its own
//! transaction, with the applied count stored in `PRAGMA user_version`.
//!
//! Rules: never edit a step that has shipped; add a new one at the end.

use rusqlite::Connection;

use crate::error::DbError;

/// Step 1: the library schema (see the crate docs for the reasoning).
const STEP_1: &str = "
CREATE TABLE rom_roots (
    id INTEGER PRIMARY KEY,
    path TEXT NOT NULL UNIQUE,
    enabled INTEGER NOT NULL DEFAULT 1,
    scan_subfolders INTEGER NOT NULL DEFAULT 1
);
CREATE TABLE platforms (
    id TEXT PRIMARY KEY
);
CREATE TABLE games (
    id INTEGER PRIMARY KEY,
    root_id INTEGER NOT NULL REFERENCES rom_roots(id),
    platform_id TEXT NOT NULL REFERENCES platforms(id),
    title TEXT NOT NULL,
    path TEXT NOT NULL UNIQUE,
    kind TEXT NOT NULL CHECK (kind IN ('rom','m3u','multidisc','tagfile','folder')),
    size INTEGER NOT NULL,
    mtime INTEGER NOT NULL,
    fingerprint INTEGER NOT NULL,
    missing INTEGER NOT NULL DEFAULT 0,
    added_at INTEGER NOT NULL,
    last_seen_scan INTEGER NOT NULL
);
CREATE INDEX games_platform ON games(platform_id, title);
CREATE INDEX games_root ON games(root_id);
CREATE TABLE game_files (
    game_id INTEGER NOT NULL REFERENCES games(id) ON DELETE CASCADE,
    path TEXT NOT NULL,
    size INTEGER NOT NULL,
    mtime INTEGER NOT NULL,
    PRIMARY KEY (game_id, path)
) WITHOUT ROWID;
CREATE TABLE game_tags (
    game_id INTEGER NOT NULL REFERENCES games(id) ON DELETE CASCADE,
    key TEXT NOT NULL,
    value TEXT NOT NULL,
    PRIMARY KEY (game_id, key)
) WITHOUT ROWID;
CREATE TABLE platform_emulator (
    platform_id TEXT PRIMARY KEY REFERENCES platforms(id),
    profile_id TEXT
);
CREATE TABLE game_emulator (
    game_id INTEGER PRIMARY KEY REFERENCES games(id) ON DELETE CASCADE,
    profile_id TEXT
);
CREATE TABLE meta (
    key TEXT PRIMARY KEY,
    value INTEGER NOT NULL
);
";

/// Step 2: the SAF tree the user granted for a root (needed to hand ROMs to emulators as
/// `content://` documents) and a small key/value table for app settings.
const STEP_2: &str = "
ALTER TABLE rom_roots ADD COLUMN saf_tree TEXT;
CREATE TABLE settings (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL
);
";

/// Step 3: per-game media (covers, heroes, logos, screenshots, videos). One row per file found
/// or chosen; `edit` is the number of a Cocoon user edit (NULL for a plain file); `protected`
/// rows are the user's choices and are never touched by an import.
const STEP_3: &str = "
CREATE TABLE game_media (
    game_id INTEGER NOT NULL REFERENCES games(id) ON DELETE CASCADE,
    kind TEXT NOT NULL CHECK (kind IN ('icon','hero','logo','screenshot','video','3dbox',
        'titlescreen','backcover','miximage','physicalmedia','manual')),
    path TEXT NOT NULL,
    source TEXT NOT NULL CHECK (source IN ('cocoon','esde','user')),
    edit INTEGER,
    protected INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (game_id, kind, path)
) WITHOUT ROWID;
";

/// Step 4: extended game metadata (synopsis, release date, developer, publisher, genres, players,
/// rating), protected user overrides, and ROM hashes cache.
const STEP_4: &str = "
CREATE TABLE game_meta (
    game_id INTEGER PRIMARY KEY REFERENCES games(id) ON DELETE CASCADE,
    description TEXT,
    release_date TEXT,
    developer TEXT,
    publisher TEXT,
    genres TEXT,
    players INTEGER,
    rating REAL,
    source TEXT NOT NULL,
    scraped_at INTEGER NOT NULL DEFAULT (unixepoch())
);
CREATE TABLE game_meta_overrides (
    game_id INTEGER NOT NULL REFERENCES games(id) ON DELETE CASCADE,
    field TEXT NOT NULL,
    value TEXT NOT NULL,
    PRIMARY KEY (game_id, field)
) WITHOUT ROWID;
";

/// Step 5: media downloaded from SteamGridDB (`sgdb`). SQLite cannot change a CHECK, so the table
/// is rebuilt with the same rows.
const STEP_5: &str = "
CREATE TABLE game_media_new (
    game_id INTEGER NOT NULL REFERENCES games(id) ON DELETE CASCADE,
    kind TEXT NOT NULL CHECK (kind IN ('icon','hero','logo','screenshot','video','3dbox',
        'titlescreen','backcover','miximage','physicalmedia','manual')),
    path TEXT NOT NULL,
    source TEXT NOT NULL CHECK (source IN ('cocoon','esde','user','sgdb')),
    edit INTEGER,
    protected INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (game_id, kind, path)
) WITHOUT ROWID;
INSERT INTO game_media_new SELECT game_id, kind, path, source, edit, protected FROM game_media;
DROP TABLE game_media;
ALTER TABLE game_media_new RENAME TO game_media;
";

/// Step 6: screenshots downloaded from the Steam store (`steam`). The table is rebuilt again with
/// the same rows, as in step 5.
const STEP_6: &str = "
CREATE TABLE game_media_new (
    game_id INTEGER NOT NULL REFERENCES games(id) ON DELETE CASCADE,
    kind TEXT NOT NULL CHECK (kind IN ('icon','hero','logo','screenshot','video','3dbox',
        'titlescreen','backcover','miximage','physicalmedia','manual')),
    path TEXT NOT NULL,
    source TEXT NOT NULL CHECK (source IN ('cocoon','esde','user','sgdb','steam')),
    edit INTEGER,
    protected INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (game_id, kind, path)
) WITHOUT ROWID;
INSERT INTO game_media_new SELECT game_id, kind, path, source, edit, protected FROM game_media;
DROP TABLE game_media;
ALTER TABLE game_media_new RENAME TO game_media;
";

/// Step 7: the user's flags on a game (favourite, hidden) and the play sessions. A session is
/// time measured on the device (`usage`, from the system's app usage events; `estimated`, from
/// the launch to the return when those events are not readable) or the total Steam reports for
/// the account (`steam`, one row per game, replaced on every import).
const STEP_7: &str = "
CREATE TABLE game_flags (
    game_id INTEGER PRIMARY KEY REFERENCES games(id) ON DELETE CASCADE,
    favorite INTEGER NOT NULL DEFAULT 0,
    hidden INTEGER NOT NULL DEFAULT 0
);
CREATE TABLE game_sessions (
    id INTEGER PRIMARY KEY,
    game_id INTEGER NOT NULL REFERENCES games(id) ON DELETE CASCADE,
    started_at INTEGER NOT NULL,
    ended_at INTEGER NOT NULL,
    seconds INTEGER NOT NULL CHECK (seconds >= 0),
    source TEXT NOT NULL CHECK (source IN ('usage','estimated','steam'))
);
CREATE INDEX game_sessions_game ON game_sessions(game_id, ended_at);
";

/// Step 8: Pods (manifest data, active/disabled state, trust key pinning, and crash health log).
const STEP_8: &str = "
CREATE TABLE pods (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    version TEXT NOT NULL,
    api INTEGER NOT NULL,
    author_name TEXT NOT NULL,
    signer TEXT NOT NULL,
    entry TEXT NOT NULL,
    description TEXT,
    slots TEXT NOT NULL,
    permissions TEXT NOT NULL,
    abis TEXT,
    homepage TEXT,
    state TEXT NOT NULL CHECK (state IN ('active','disabled_by_user','disabled_by_crashes','incompatible')),
    installed_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);
CREATE TABLE pod_trust (
    id TEXT PRIMARY KEY,
    signer TEXT NOT NULL,
    trusted_at INTEGER NOT NULL
);
CREATE TABLE pod_health (
    id INTEGER PRIMARY KEY,
    pod_id TEXT NOT NULL REFERENCES pods(id) ON DELETE CASCADE,
    crashed_at INTEGER NOT NULL,
    reason TEXT
);
CREATE INDEX pod_health_pod ON pod_health(pod_id, crashed_at);
";

/// Step 9: the digests of the files of each game (CRC32, MD5, SHA1), for matching metadata
/// and, later, achievements. One row per file, or per entry for a zip, a 7z or a RAR (`entry` is the
/// path inside, empty otherwise). `file_size` and `file_mtime` are those of the file when it was
/// hashed: the row is current only while they equal the ones in `game_files`, so an unchanged
/// file is never read again. A file that cannot be hashed for a lasting reason (too large,
/// encrypted, damaged) has one row with `error` set and no digests, so it is not retried either.
const STEP_9: &str = "
CREATE TABLE rom_hashes (
    game_id INTEGER NOT NULL REFERENCES games(id) ON DELETE CASCADE,
    file_path TEXT NOT NULL,
    entry TEXT NOT NULL DEFAULT '',
    file_size INTEGER NOT NULL,
    file_mtime INTEGER NOT NULL,
    container TEXT NOT NULL CHECK (container IN ('raw','zip','7z','chd')),
    size INTEGER NOT NULL DEFAULT 0,
    crc32 TEXT,
    md5 TEXT,
    sha1 TEXT,
    header_bytes INTEGER NOT NULL DEFAULT 0,
    hl_crc32 TEXT,
    hl_md5 TEXT,
    hl_sha1 TEXT,
    error TEXT,
    hashed_at INTEGER NOT NULL DEFAULT (unixepoch()),
    PRIMARY KEY (game_id, file_path, entry)
) WITHOUT ROWID;
CREATE INDEX rom_hashes_crc32 ON rom_hashes(crc32);
CREATE INDEX rom_hashes_sha1 ON rom_hashes(sha1);
";

/// Step 10: manual folders (collections) the user creates. A game can be in several folders;
/// `position` is its place inside one, for the hand-made order. Deleting a folder or a game
/// removes the memberships.
const STEP_10: &str = "
CREATE TABLE collections (
    id INTEGER PRIMARY KEY,
    name TEXT NOT NULL UNIQUE COLLATE NOCASE,
    created_at INTEGER NOT NULL DEFAULT (unixepoch())
);
CREATE TABLE collection_games (
    collection_id INTEGER NOT NULL REFERENCES collections(id) ON DELETE CASCADE,
    game_id INTEGER NOT NULL REFERENCES games(id) ON DELETE CASCADE,
    position INTEGER NOT NULL,
    PRIMARY KEY (collection_id, game_id)
) WITHOUT ROWID;
CREATE INDEX collection_games_game ON collection_games(game_id);
";

/// Step 11: hand-made sessions and the apps left out of tracking (RF-41). SQLite cannot change a
/// CHECK, so `game_sessions` is rebuilt with the same rows and a `manual` source;
/// `session_excluded_apps` lists the packages whose play time is not recorded.
const STEP_11: &str = "
CREATE TABLE game_sessions_new (
    id INTEGER PRIMARY KEY,
    game_id INTEGER NOT NULL REFERENCES games(id) ON DELETE CASCADE,
    started_at INTEGER NOT NULL,
    ended_at INTEGER NOT NULL,
    seconds INTEGER NOT NULL CHECK (seconds >= 0),
    source TEXT NOT NULL CHECK (source IN ('usage','estimated','steam','manual'))
);
INSERT INTO game_sessions_new SELECT id, game_id, started_at, ended_at, seconds, source
    FROM game_sessions;
DROP TABLE game_sessions;
ALTER TABLE game_sessions_new RENAME TO game_sessions;
CREATE INDEX game_sessions_game ON game_sessions(game_id, ended_at);
CREATE TABLE session_excluded_apps (
    package TEXT PRIMARY KEY
) WITHOUT ROWID;
";

/// Step 12: the catalogue name of a game (`game_meta.title`, kept when another source rewrites the
/// row) and the record of what each offline lookup found (`meta_lookups`): one row per game and
/// source saying it matched or did not, and when, so a game with no match is not asked again at
/// every scan. Only definite answers are stored, never errors.
const STEP_12: &str = "
ALTER TABLE game_meta ADD COLUMN title TEXT;
CREATE TABLE meta_lookups (
    game_id INTEGER NOT NULL REFERENCES games(id) ON DELETE CASCADE,
    source TEXT NOT NULL,
    matched INTEGER NOT NULL CHECK (matched IN (0,1)),
    checked_at INTEGER NOT NULL,
    PRIMARY KEY (game_id, source)
) WITHOUT ROWID;
";

/// Step 13: how long a game takes to beat, from HowLongToBeat: the site's game id and the three
/// times in hours (main story, main story plus extras, completionist). A time the site lacks is
/// NULL. One row per game, removed with it.
const STEP_13: &str = "
CREATE TABLE game_hltb (
    game_id INTEGER PRIMARY KEY REFERENCES games(id) ON DELETE CASCADE,
    hltb_id INTEGER NOT NULL,
    main_hours REAL,
    extra_hours REAL,
    complete_hours REAL,
    updated_at INTEGER NOT NULL
);
";

/// Step 14: art downloaded from ScreenScraper (`screenscraper`). The media table is rebuilt with
/// the same rows, as in steps 5 and 6.
const STEP_14: &str = "
CREATE TABLE game_media_new (
    game_id INTEGER NOT NULL REFERENCES games(id) ON DELETE CASCADE,
    kind TEXT NOT NULL CHECK (kind IN ('icon','hero','logo','screenshot','video','3dbox',
        'titlescreen','backcover','miximage','physicalmedia','manual')),
    path TEXT NOT NULL,
    source TEXT NOT NULL CHECK (source IN ('cocoon','esde','user','sgdb','steam','screenscraper')),
    edit INTEGER,
    protected INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (game_id, kind, path)
) WITHOUT ROWID;
INSERT INTO game_media_new SELECT game_id, kind, path, source, edit, protected FROM game_media;
DROP TABLE game_media;
ALTER TABLE game_media_new RENAME TO game_media;
";

/// Step 15: art downloaded from the Nintendo eShop and Nintendo of Europe's store (`eshop`). The
/// media table is rebuilt with the same rows, as in step 14.
const STEP_15: &str = "
CREATE TABLE game_media_new (
    game_id INTEGER NOT NULL REFERENCES games(id) ON DELETE CASCADE,
    kind TEXT NOT NULL CHECK (kind IN ('icon','hero','logo','screenshot','video','3dbox',
        'titlescreen','backcover','miximage','physicalmedia','manual')),
    path TEXT NOT NULL,
    source TEXT NOT NULL CHECK (source IN ('cocoon','esde','user','sgdb','steam','screenscraper',
        'eshop')),
    edit INTEGER,
    protected INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (game_id, kind, path)
) WITHOUT ROWID;
INSERT INTO game_media_new SELECT game_id, kind, path, source, edit, protected FROM game_media;
DROP TABLE game_media;
ALTER TABLE game_media_new RENAME TO game_media;
";

/// Step 16: art downloaded from libretro-thumbnails (`thumbnails`), and the catalogue name of the
/// game as libretro-database lists it (`game_dat_names`, one row per game, removed with it), which
/// is also the name of its images there. The media table is rebuilt with the same rows, as in
/// step 15.
const STEP_16: &str = "
CREATE TABLE game_media_new (
    game_id INTEGER NOT NULL REFERENCES games(id) ON DELETE CASCADE,
    kind TEXT NOT NULL CHECK (kind IN ('icon','hero','logo','screenshot','video','3dbox',
        'titlescreen','backcover','miximage','physicalmedia','manual')),
    path TEXT NOT NULL,
    source TEXT NOT NULL CHECK (source IN ('cocoon','esde','user','sgdb','steam','screenscraper',
        'eshop','thumbnails')),
    edit INTEGER,
    protected INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (game_id, kind, path)
) WITHOUT ROWID;
INSERT INTO game_media_new SELECT game_id, kind, path, source, edit, protected FROM game_media;
DROP TABLE game_media;
ALTER TABLE game_media_new RENAME TO game_media;
CREATE TABLE game_dat_names (
    game_id INTEGER PRIMARY KEY REFERENCES games(id) ON DELETE CASCADE,
    name TEXT NOT NULL
);
";

/// Step 17: which source wrote each text field of a game's metadata (`meta_field_sources`, one row
/// per game and field, removed with the game), so that a run whose sources finish in any order
/// still keeps the field of the source of highest priority, and the sheet can say where a value
/// came from.
const STEP_17: &str = "
CREATE TABLE meta_field_sources (
    game_id INTEGER NOT NULL REFERENCES games(id) ON DELETE CASCADE,
    field TEXT NOT NULL,
    source TEXT NOT NULL,
    written_at INTEGER NOT NULL,
    PRIMARY KEY (game_id, field)
) WITHOUT ROWID;
";

/// Step 18: achievements. `achievement_games` keeps, per game, the RetroAchievements hash of its
/// main file (current while the file's size and mtime are unchanged) and the game of the site it
/// matched, by hash or chosen by hand; `achievement_cache` keeps the last reading of the
/// achievements of a game per service (our JSON of the set), to draw them without the network and
/// to see what a session unlocked; `ra_game_lists` keeps the RetroAchievements game list of a
/// console, for matching by hand. All three go with the game or are replaceable.
const STEP_18: &str = "
CREATE TABLE achievement_games (
    game_id INTEGER PRIMARY KEY REFERENCES games(id) ON DELETE CASCADE,
    console_id INTEGER NOT NULL,
    ra_hash TEXT,
    hash_error TEXT,
    file_path TEXT,
    file_size INTEGER,
    file_mtime INTEGER,
    ra_game_id INTEGER,
    match_source TEXT CHECK (match_source IN ('hash','manual')),
    checked_at INTEGER NOT NULL
);
CREATE INDEX achievement_games_hash ON achievement_games(ra_hash);
CREATE TABLE achievement_cache (
    game_id INTEGER NOT NULL REFERENCES games(id) ON DELETE CASCADE,
    source TEXT NOT NULL CHECK (source IN ('ra','steam')),
    fetched_at INTEGER NOT NULL,
    total INTEGER NOT NULL,
    unlocked INTEGER NOT NULL,
    body TEXT NOT NULL,
    PRIMARY KEY (game_id, source)
) WITHOUT ROWID;
CREATE TABLE ra_game_lists (
    console_id INTEGER PRIMARY KEY,
    fetched_at INTEGER NOT NULL,
    body TEXT NOT NULL
);
";

/// Step 19: the saves vault (RF-58). `save_snapshots` is one version of a scope (a location of an
/// emulator, for one game or shared), `save_snapshot_files` its files with their SHA-256 (the
/// content is in the blob store under the app's data folder), `save_folders` the folder the user
/// chose for an emulator. A game's snapshots go with the game; a shared scope has no game.
const STEP_19: &str = "
CREATE TABLE save_snapshots (
    id INTEGER PRIMARY KEY,
    emulator_id TEXT NOT NULL,
    location_id TEXT NOT NULL,
    game_id INTEGER REFERENCES games(id) ON DELETE CASCADE,
    platform_id TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    reason TEXT NOT NULL CHECK (reason IN ('manual','session_end','before_restore','import')),
    label TEXT,
    pinned INTEGER NOT NULL DEFAULT 0,
    digest TEXT NOT NULL,
    size INTEGER NOT NULL,
    file_count INTEGER NOT NULL
);
CREATE INDEX save_snapshots_scope
    ON save_snapshots(emulator_id, location_id, game_id, created_at);
CREATE INDEX save_snapshots_platform ON save_snapshots(platform_id);
CREATE TABLE save_snapshot_files (
    snapshot_id INTEGER NOT NULL REFERENCES save_snapshots(id) ON DELETE CASCADE,
    path TEXT NOT NULL,
    size INTEGER NOT NULL,
    sha256 TEXT NOT NULL,
    mtime_ms INTEGER NOT NULL,
    PRIMARY KEY (snapshot_id, path)
) WITHOUT ROWID;
CREATE TABLE save_folders (
    emulator_id TEXT PRIMARY KEY,
    path TEXT NOT NULL
);
";

/// Step 20: the digests of the entries of a RAR, as for a zip or a 7z. The table is rebuilt to
/// accept the `rar` container; the rows of a `.rar` file hashed before (the archive itself, as a
/// plain file) are dropped so the next run hashes its entries.
const STEP_20: &str = "
CREATE TABLE rom_hashes_new (
    game_id INTEGER NOT NULL REFERENCES games(id) ON DELETE CASCADE,
    file_path TEXT NOT NULL,
    entry TEXT NOT NULL DEFAULT '',
    file_size INTEGER NOT NULL,
    file_mtime INTEGER NOT NULL,
    container TEXT NOT NULL CHECK (container IN ('raw','zip','7z','chd','rar')),
    size INTEGER NOT NULL DEFAULT 0,
    crc32 TEXT,
    md5 TEXT,
    sha1 TEXT,
    header_bytes INTEGER NOT NULL DEFAULT 0,
    hl_crc32 TEXT,
    hl_md5 TEXT,
    hl_sha1 TEXT,
    error TEXT,
    hashed_at INTEGER NOT NULL DEFAULT (unixepoch()),
    PRIMARY KEY (game_id, file_path, entry)
) WITHOUT ROWID;
INSERT INTO rom_hashes_new SELECT
    game_id, file_path, entry, file_size, file_mtime, container, size, crc32, md5, sha1,
    header_bytes, hl_crc32, hl_md5, hl_sha1, error, hashed_at
FROM rom_hashes WHERE lower(file_path) NOT LIKE '%.rar';
DROP TABLE rom_hashes;
ALTER TABLE rom_hashes_new RENAME TO rom_hashes;
CREATE INDEX rom_hashes_crc32 ON rom_hashes(crc32);
CREATE INDEX rom_hashes_sha1 ON rom_hashes(sha1);
";

/// Step 21: the display a game starts on in the dual-screen mode, chosen for one game or for a
/// whole console (`HERO` or `GRID`); without a row the global setting decides.
const STEP_21: &str = "
CREATE TABLE game_launch_screen (
    game_id INTEGER PRIMARY KEY REFERENCES games(id) ON DELETE CASCADE,
    screen TEXT NOT NULL CHECK (screen IN ('HERO','GRID'))
);
CREATE TABLE platform_launch_screen (
    platform_id TEXT PRIMARY KEY,
    screen TEXT NOT NULL CHECK (screen IN ('HERO','GRID'))
);
";

/// Step 22: the button remapping of each controller (RF-38): which button a physical button
/// acts as, for one controller (`controller` is the app's key of the device). Only the buttons
/// moved from their own place have a row.
const STEP_22: &str = "
CREATE TABLE controller_remaps (
    controller TEXT NOT NULL,
    physical TEXT NOT NULL,
    logical TEXT NOT NULL,
    PRIMARY KEY (controller, physical)
) WITHOUT ROWID;
";

/// Step 23: the screenshots and videos found in the capture folders (RF-66), each with the
/// time it was taken and the game it belongs to: matched with the sessions, or chosen by the
/// user (`manual`), which a later match never changes. A game removed leaves its captures
/// without a game.
const STEP_23: &str = "
CREATE TABLE captures (
    path TEXT PRIMARY KEY,
    kind TEXT NOT NULL CHECK (kind IN ('screenshot','video')),
    taken_at INTEGER NOT NULL,
    size INTEGER NOT NULL,
    game_id INTEGER REFERENCES games(id) ON DELETE SET NULL,
    manual INTEGER NOT NULL DEFAULT 0,
    favorite INTEGER NOT NULL DEFAULT 0
) WITHOUT ROWID;
CREATE INDEX captures_game ON captures(game_id, taken_at);
";

/// Step 24: the recorded performance sessions (RF-91, `docs/spec/perf.md`). A row of `perf_runs`
/// is one recording of a game: when, at what interval, whether Shizuku gave the frame data, the
/// session it was linked to, the summary numbers a list shows and the compressed series
/// (`data`). A game removed takes its recordings with it; a session removed only unlinks them.
/// `perf_games` holds the games the user asked to record every time. Recordings are left out of
/// backups (`Db::copy_to`).
const STEP_24: &str = "
CREATE TABLE perf_runs (
    id INTEGER PRIMARY KEY,
    game_id INTEGER NOT NULL REFERENCES games(id) ON DELETE CASCADE,
    session_id INTEGER REFERENCES game_sessions(id) ON DELETE SET NULL,
    started_at INTEGER NOT NULL,
    ended_at INTEGER NOT NULL,
    interval_ms INTEGER NOT NULL,
    shizuku INTEGER NOT NULL DEFAULT 0,
    complete INTEGER NOT NULL DEFAULT 0,
    samples INTEGER NOT NULL DEFAULT 0,
    frames INTEGER NOT NULL DEFAULT 0,
    fps_avg REAL,
    fps_low1 REAL,
    fps_low01 REAL,
    frame_time_max_ms REAL,
    power_avg_mw REAL,
    temp_max_c REAL,
    cpu_load_avg_pct REAL,
    gpu_load_avg_pct REAL,
    data BLOB NOT NULL
);
CREATE INDEX perf_runs_game ON perf_runs(game_id, started_at);
CREATE INDEX perf_runs_session ON perf_runs(session_id);
CREATE TABLE perf_games (
    game_id INTEGER PRIMARY KEY REFERENCES games(id) ON DELETE CASCADE,
    always INTEGER NOT NULL DEFAULT 0
);
";

/// Step 25: the number of hitches (frames that stutter, `docs/spec/perf.md` §5.1) of a recording,
/// a summary column next to the frame rate. Empty for recordings made before it and for those
/// without frame data: a missing count is not a zero.
const STEP_25: &str = "
ALTER TABLE perf_runs ADD COLUMN hitches INTEGER;
";

/// All steps in order; step `n` is `MIGRATIONS[n - 1]`.
pub const MIGRATIONS: &[&str] = &[
    STEP_1, STEP_2, STEP_3, STEP_4, STEP_5, STEP_6, STEP_7, STEP_8, STEP_9, STEP_10, STEP_11,
    STEP_12, STEP_13, STEP_14, STEP_15, STEP_16, STEP_17, STEP_18, STEP_19, STEP_20, STEP_21,
    STEP_22, STEP_23, STEP_24, STEP_25,
];

/// Reads the schema version of the open database.
pub fn current_version(conn: &Connection) -> Result<u32, DbError> {
    Ok(conn.query_row("PRAGMA user_version", [], |row| row.get(0))?)
}

/// Brings the database to the latest schema. Safe to call on every open: already applied steps
/// are skipped. Refuses a database from a newer app version.
pub fn migrate(conn: &Connection) -> Result<(), DbError> {
    let found = current_version(conn)?;
    let supported = MIGRATIONS.len() as u32;
    if found > supported {
        return Err(DbError::NewerSchema { found, supported });
    }
    for (index, sql) in MIGRATIONS.iter().enumerate().skip(found as usize) {
        let tx = conn.unchecked_transaction()?;
        tx.execute_batch(sql)?;
        tx.execute_batch(&format!("PRAGMA user_version = {}", index + 1))?;
        tx.commit()?;
    }
    Ok(())
}
