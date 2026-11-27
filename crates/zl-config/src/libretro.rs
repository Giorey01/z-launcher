//! libretro-database: the offline game catalogue used to name games and fill their metadata by
//! ROM digest.

/// Where the raw files of the libretro-database repository are served from (default branch).
/// Dat file paths are appended to it, with spaces and other unsafe characters percent-encoded.
pub const LIBRETRO_RAW_BASE: &str =
    "https://raw.githubusercontent.com/libretro/libretro-database/master";

/// Seconds a downloaded dat file is trusted before it is fetched again: 30 days. The catalogue
/// changes a few times a month and a stale copy only misses the newest releases, so a longer
/// period saves the data the user pays for without costing matches.
pub const LIBRETRO_REFRESH_SECS: i64 = 30 * 24 * 60 * 60;

/// Folder of the app data folder where the downloaded dat files are kept, one sub-folder per
/// kind (`no-intro`, `redump`, `genre`, ...).
pub const LIBRETRO_CACHE_FOLDER: &str = "metadata/libretro";

/// Wait, in milliseconds, between two downloads. The files are static and served by a CDN; the
/// pause only keeps a first run over many platforms from being a burst.
pub const LIBRETRO_PAUSE_MS: u64 = 250;
