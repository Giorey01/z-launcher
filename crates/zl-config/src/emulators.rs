//! Tunables of the emulator manager (RF-12): how often the release sources are asked, what is
//! shown of a changelog and where the downloaded APKs wait for the installer.

/// Name of the file, in the app data folder, that keeps what the sources answered last (the
/// latest release of each, its `ETag` and when it was asked).
pub const CACHE_FILE_NAME: &str = "emulator-releases.json";

/// Seconds an answer of a source is trusted before the sources are asked again (6 hours). The
/// sources are public and free: GitHub lets an anonymous client make only 60 requests an hour, and
/// a check makes about a dozen, so asking every time the page opens would run it out. A
/// check the user asks for ignores this and sends only a conditional request.
pub const CACHE_TTL_SECS: u64 = 6 * 60 * 60;

/// Seconds between two automatic checks (a day), when the user turned them on. Longer than the
/// cache lifetime on purpose: an emulator rarely ships twice a day.
pub const AUTO_CHECK_INTERVAL_SECS: u64 = 24 * 60 * 60;

/// The `User-Agent` of the requests. GitHub refuses a request without one; it names the app and
/// nothing about the person or the device.
pub const USER_AGENT: &str = "Z-Launcher";

/// Characters of a release's notes kept for the list (a few paragraphs): the rest is a click away
/// on the release page, and a whole changelog does not fit a handheld screen.
pub const CHANGELOG_EXCERPT_CHARS: usize = 600;

/// Name of the folder, in the app cache, where the downloaded APKs wait for the installer. The
/// system may empty a cache folder when the storage runs low, which is fine: the APK is fetched
/// again.
pub const DOWNLOAD_DIR_NAME: &str = "emulator-apks";
