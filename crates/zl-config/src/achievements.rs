//! Achievements: the RetroAchievements and Steam services, what is cached and for how long.

/// Site of RetroAchievements (no trailing slash): its Web API and its game-by-hash lookup.
pub const RA_BASE_URL: &str = "https://retroachievements.org";

/// Where the achievement badges are served from (no trailing slash).
pub const RA_MEDIA_BASE_URL: &str = "https://media.retroachievements.org";

/// Sent as the user agent to RetroAchievements: its documentation asks clients to identify
/// themselves, and nothing about the user goes in it.
pub const RA_USER_AGENT: &str = "ZLauncher";

/// Seconds the achievements of a game are served from the cache before the site is asked again
/// (opening the tab twice in a row costs one request). A check after a session ignores it.
pub const ACHIEVEMENTS_TTL_SECS: i64 = 600;

/// Seconds the RetroAchievements game list of a console is kept: it changes slowly and is large.
pub const RA_GAME_LIST_TTL_SECS: i64 = 7 * 24 * 3600;

/// Seconds before a hash the site did not know is asked about again (a set may be added later).
pub const RA_UNMATCHED_RETRY_SECS: i64 = 24 * 3600;

/// Largest ROM (bytes) read out of a zip to be hashed from memory.
pub const MAX_ZIPPED_ROM_BYTES: u64 = 128 * 1024 * 1024;

/// Hits a manual search of the RetroAchievements game list returns at most.
pub const RA_SEARCH_LIMIT: usize = 30;

/// Names of newly unlocked achievements a notice of the app lists before it says "and more".
pub const NEWS_MAX_TITLES: usize = 3;

/// Site of the Steam Web API (no trailing slash).
pub const STEAM_API_BASE_URL: &str = "https://api.steampowered.com";

/// Where Steam serves achievement icons (the schema gives a full address already; this is used when it gives only a hash).
pub const STEAM_ICON_BASE_URL: &str =
    "https://cdn.cloudflare.steamstatic.com/steamcommunity/public/images/apps";
