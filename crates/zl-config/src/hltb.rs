//! HowLongToBeat: a website without an official API, so every number here is about being polite
//! to it and about finding its search endpoint, which the site moves from time to time.

/// Site the times come from (no trailing slash).
pub const HLTB_BASE_URL: &str = "https://howlongtobeat.com";

/// User agent sent to the site. It refuses short or obviously automated ones, so this is a
/// plain browser-style string with nothing about the user or the app version in it.
pub const HLTB_USER_AGENT: &str = "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/130.0.0.0 Safari/537.36";

/// The search endpoint used when it cannot be found in the site's scripts.
pub const HLTB_FALLBACK_PATH: &str = "/api/search/site";

/// How long (seconds) a discovered search endpoint is trusted before it is looked for again.
pub const HLTB_ENDPOINT_TTL_SECS: u64 = 3600;

/// How long (seconds) a search token is trusted before a new one is asked for.
pub const HLTB_TOKEN_TTL_SECS: u64 = 300;

/// Statuses that mean "token refused or endpoint moved": discover both again, once.
pub const HLTB_REDISCOVER_STATUSES: [u16; 4] = [401, 403, 404, 405];

/// How long (seconds) the run waits after a 429; the site sends no `Retry-After`.
pub const HLTB_RATE_LIMIT_PAUSE_SECS: u64 = 60;

/// Results asked per search.
pub const HLTB_SEARCH_SIZE: usize = 20;

/// Minimum wait (milliseconds) between two requests of any kind to the site. The run goes one
/// request at a time; 2 s keeps a large library well under what the site tolerates.
pub const HLTB_REQUEST_GAP_MS: u64 = 2_000;

/// Failed games in a row (network, or a 429 right after a pause) after which the run stops.
pub const HLTB_STOP_AFTER_FAILURES: u32 = 3;

/// Minimum similarity (0 to 1, bigram overlap of the normalised titles) for a title that is not
/// spelled like any entry of the site to still count as that entry.
pub const HLTB_MIN_SIMILARITY: f64 = 0.85;

/// How far (0 to 1) the best similar entry must be ahead of the next one, else the title is
/// ambiguous and gets no match.
pub const HLTB_MIN_MARGIN: f64 = 0.05;

/// Pause slice (milliseconds) of a long wait, so a cancel is noticed within one slice.
pub const HLTB_WAIT_SLICE_MS: u64 = 500;
