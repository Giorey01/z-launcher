//! GameTDB: the game database of Nintendo and PlayStation 3 titles, matched by the game id the
//! disc or cartridge carries.

/// Where the XML dumps are served from. A dump is `<base>/<name>.zip` (`wiitdb`, `wiiutdb`,
/// `dstdb`, `3dstdb`, `ps3tdb`); no account is needed.
pub const GAMETDB_BASE: &str = "https://www.gametdb.com";

/// Seconds a downloaded dump is trusted before it is fetched again: 30 days. The site rebuilds
/// the dumps every hour, but a stale copy only misses the newest releases, and a dump is up to
/// ten megabytes the user pays for.
pub const GAMETDB_REFRESH_SECS: i64 = 30 * 24 * 60 * 60;

/// Folder of the app data folder where the compact indexes made from the dumps are kept (the
/// XML itself is not kept).
pub const GAMETDB_CACHE_FOLDER: &str = "metadata/gametdb";

/// Languages tried for the title and the synopsis, first wanted first, before the language of the
/// app: Italian is the project's first language. English closes the list in the code.
pub const GAMETDB_PREFERRED_LANGUAGES: [&str; 1] = ["IT"];
