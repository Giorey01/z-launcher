//! Nintendo Switch metadata without an account: the titledb catalogue and the public search of
//! Nintendo of Europe's store.

/// Where the raw language files of titledb are served from (default branch). The file name of
/// the language is appended.
pub const TITLEDB_RAW_BASE: &str = "https://raw.githubusercontent.com/blawar/titledb/master";

/// The titledb file used when the app's language has none, and the one a failed download falls
/// back to. English is the one every title has.
pub const TITLEDB_DEFAULT_FILE: &str = "US.en.json";

/// The titledb file for each app language (ISO 639-1). A language not listed here uses
/// [`TITLEDB_DEFAULT_FILE`]. One file per language is enough: the launcher shows one text.
pub const TITLEDB_LANGUAGE_FILES: &[(&str, &str)] = &[
    ("en", "US.en.json"),
    ("it", "IT.it.json"),
    ("de", "DE.de.json"),
    ("fr", "FR.fr.json"),
    ("es", "ES.es.json"),
    ("pt", "PT.pt.json"),
    ("nl", "NL.nl.json"),
    ("ru", "RU.ru.json"),
    ("ja", "JP.ja.json"),
    ("ko", "KR.ko.json"),
];

/// Seconds the compact index built from a titledb file is trusted before the file is downloaded
/// again: 14 days. The catalogue grows every week but a stale copy only misses the newest
/// releases, and the file is tens of megabytes.
pub const TITLEDB_REFRESH_SECS: i64 = 14 * 24 * 60 * 60;

/// Folder of the app data folder where the titledb indexes are kept.
pub const TITLEDB_CACHE_FOLDER: &str = "metadata/titledb";

/// Screenshots kept per game from titledb (a game lists up to about 6).
pub const SWITCH_MAX_SCREENSHOTS: usize = 6;

/// Folder (under `media/` of the app's data folder) of the art downloaded for Switch games.
pub const SWITCH_MEDIA_FOLDER: &str = "switch";

/// The name the fallback search is recorded under in the lookups, apart from the catalogue's own
/// answer (so a game titledb knows is not also searched for).
pub const NINTENDO_EU_LOOKUP: &str = "switch_eu";

/// Host the eShop art of titledb must come from; any other address in the file is not downloaded.
pub const ESHOP_MEDIA_HOST: &str = "img-eshop.cdn.nintendo.net";

/// The search of Nintendo of Europe's store (the one behind the search box of its site). It
/// needs no account and has no documented terms, so it is asked gently and only as a fallback.
pub const NINTENDO_EU_SEARCH: &str = "https://searching.nintendo-europe.com/en/select";

/// Prefix of the addresses of Nintendo of Europe's art; any other address is not downloaded.
pub const NINTENDO_EU_MEDIA_PREFIX: &str = "https://www.nintendo.com/eu/media/";

/// Results asked of the search for one game: enough to find the right title among namesakes.
pub const NINTENDO_EU_ROWS: u32 = 10;

/// Wait between two searches (milliseconds). The endpoint states no limit; one request a second
/// is far below what its own search box produces.
pub const NINTENDO_EU_DELAY_MS: u64 = 1_000;

/// Seconds after which a game the search did not know is asked again: 60 days. The store gains
/// titles every week, but a Switch game that is not there is rarely added later.
pub const NINTENDO_EU_RETRY_SECS: i64 = 60 * 24 * 60 * 60;

/// System name the search gives to the games of the first Switch.
pub const NINTENDO_SYSTEM_SWITCH: &str = "Nintendo Switch";

/// Language assumed for the texts when the app has not told the core its own (ISO 639-1).
pub const DEFAULT_TEXT_LANGUAGE: &str = "en";

/// Shortest key (in characters) that may match another title by a word prefix; shorter titles
/// only match exactly, so a short name does not take every title that starts with it.
pub const MATCH_MIN_PREFIX_LEN: usize = 5;
