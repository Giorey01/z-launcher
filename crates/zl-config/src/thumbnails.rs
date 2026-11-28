//! libretro-thumbnails: box art, title screens and in-game snapshots named after the catalogue.

/// Where the images are served from. A system folder (`Sony - PlayStation`), a kind folder and
/// the file follow it.
pub const THUMBNAILS_BASE: &str = "https://thumbnails.libretro.com";

/// Folder of the box art of a system; becomes the cover.
pub const KIND_BOXARTS: &str = "Named_Boxarts";

/// Folder of the title screens of a system.
pub const KIND_TITLES: &str = "Named_Titles";

/// Folder of the in-game snapshots of a system.
pub const KIND_SNAPS: &str = "Named_Snaps";

/// Characters the repository replaces with `_` in a file name (its README names them): they
/// cannot be in a file name on every system. Not a tunable: the files are named this way.
pub const FILE_NAME_REPLACED: &str = "&*/:`<>?\\|";

/// Folder of the app data folder where the listings of the system folders are kept.
pub const THUMBNAILS_CACHE_FOLDER: &str = "metadata/libretro-thumbnails";

/// Folder (under `media/` of the app data folder) where the downloaded images are kept, one
/// sub-folder per platform and kind.
pub const THUMBNAILS_MEDIA_FOLDER: &str = "libretro-thumbnails";

/// Seconds a listing is trusted before it is read again: 14 days. The repository grows every few
/// days, but a game that has no image today is not worth a daily request for a long folder; a
/// remembered "no image" is asked again after the same time.
pub const THUMBNAILS_REFRESH_SECS: i64 = 14 * 24 * 60 * 60;

/// Shortest key, in characters, the looser name match (articles and `and` ignored) may use, so
/// a short title does not stand for another one.
pub const THUMBNAILS_LOOSE_MIN_KEY: usize = 4;

/// Failed downloads in a row after which the run stops as offline.
pub const THUMBNAILS_OFFLINE_AFTER: u32 = 6;
