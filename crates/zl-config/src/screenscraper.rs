//! ScreenScraper (screenscraper.fr, API v2): the address, the pace and the limits we keep to.

/// Base URL of the API.
pub const API_BASE: &str = "https://api.screenscraper.fr/api2";

/// Wait between two requests of a run, in milliseconds. Accounts without a donation may use one
/// request at a time; a run is sequential and this pause keeps it well inside the server's rate.
pub const PAUSE_MS: u64 = 500;

/// Failed games in a row after which the run stops as offline.
pub const OFFLINE_AFTER_FAILURES: u32 = 3;

/// Screenshots kept per game, when the game has none yet.
pub const MAX_SCREENSHOTS: usize = 3;

/// Host suffix every media address must have; any other address in an answer is not downloaded.
pub const MEDIA_HOST_SUFFIX: &str = ".screenscraper.fr";

/// Folder (under the app's data folder) of the media downloaded from ScreenScraper, one
/// sub-folder per platform and kind.
pub const MEDIA_FOLDER: &str = "media/screenscraper";

/// Language of texts when the app has not said which one it shows, and the fallback when a text
/// is missing in the app's language.
pub const FALLBACK_LANGUAGE: &str = "en";

/// Longest user name or password accepted in the account dialog, in characters.
pub const MAX_ACCOUNT_FIELD_LEN: usize = 128;

/// Seconds in a day: the quota of ScreenScraper is counted per day, so a run that hit it waits
/// for the next one.
pub const QUOTA_DAY_SECS: i64 = 86_400;
