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

/// Regions in the order a name match prefers them when the file name names none of the regions
/// of the candidates (the "best" release for an unmarked file). Spelled as the catalogue does.
pub const NAME_REGION_PREFERENCE: &[&str] = &["World", "Europe", "USA", "Japan"];

/// Region words the catalogue writes in a parenthesis group of a name (`(USA, Europe)`). A group
/// made only of these is a region group; the preferred ones above are included.
pub const NAME_REGIONS: &[&str] = &[
    "World",
    "Europe",
    "USA",
    "Japan",
    "Asia",
    "Australia",
    "Brazil",
    "Canada",
    "China",
    "Denmark",
    "Finland",
    "France",
    "Germany",
    "Greece",
    "Hong Kong",
    "Italy",
    "Korea",
    "Mexico",
    "Netherlands",
    "Norway",
    "Poland",
    "Portugal",
    "Russia",
    "Scandinavia",
    "Spain",
    "Sweden",
    "Taiwan",
    "Unknown",
];

/// Words (lower case) that open a tag marking an unfinished or special release (`(Beta 2)`,
/// `(Proto)`, `(Demo)`, `(Sample)`). Such an entry is chosen only when the file name carries the
/// same mark.
pub const NAME_PRERELEASE_WORDS: &[&str] = &["beta", "proto", "demo", "sample"];

/// When the matching logic last became able to find games it could not before (Unix seconds,
/// 2026-11-28 in the morning: the name fallback). A "no match" recorded earlier than this was given by the older
/// logic and is asked again once, whatever the age of the dat files; raise it when matching
/// improves again.
pub const LIBRETRO_MATCHER_CHANGED_AT: i64 = 1_795_800_000;
