//! Tunables of the backup and restore of the whole configuration (RF-71): where backups go,
//! how many are kept, what is part of one and the bounds a restored archive must respect.
//! The format is in `docs/spec/backup.md`.

/// Folder of the backups on shared storage, relative to its root, when the user chose none. It is
/// next to the other exports (`saves::EXPORT_DIR`) so everything the launcher writes for the user
/// is under `Download/ZLauncher`.
pub const DEFAULT_DIR: &str = "Download/ZLauncher/backup";

/// First part of the file name of a backup: `ZLauncher-<kind>-<date>-<time>.zip`.
pub const FILE_PREFIX: &str = "ZLauncher";

/// Extension of a backup file, without the dot: a plain ZIP any tool opens.
pub const FILE_EXTENSION: &str = "zip";

/// Backups made by the weekly schedule that are kept; older ones are deleted after a new one.
/// Four weeks of copies cover a month without a backup folder that grows for ever.
pub const KEEP_AUTOMATIC: usize = 4;

/// Safety backups (taken just before a restore) that are kept. Three let the user undo a
/// restore and the one before it; each can be as big as the whole vault, so not more.
pub const KEEP_SAFETY: usize = 3;

/// Days between two automatic backups.
pub const AUTOMATIC_INTERVAL_DAYS: u64 = 7;

/// Seconds in a day, to turn [`AUTOMATIC_INTERVAL_DAYS`] into the unit the dates use.
pub const SECONDS_PER_DAY: u64 = 86_400;

/// Folders of the app data folder that are always part of a backup: installed themes and packs,
/// the user's own art, the jingles. `themes` and `assets` mirror the names the theme store
/// uses; the other two come from `theme::USER_ART_DIR_NAME` and `jingles::JINGLES_DIR_NAME`.
pub const ESSENTIAL_DIRS: [&str; 4] = ["themes", "assets", "user", "jingles"];

/// Folder of the downloaded art (covers, heroes, screenshots). Optional: it is large and can
/// be downloaded again, but the user may not want to wait for it.
pub const MEDIA_DIR: &str = "media";

/// Settings rows that held an API key in older versions. They are blanked in the copy of the
/// database; the keys proper are in the Keystore and never leave it.
pub const SECRET_SETTING_ROWS: [&str; 2] = ["scraper.steamgriddb_key", "steam.web_api_key"];

/// Settings rows whose value is a path on the storage, rewritten when the storage differs.
pub const PATH_SETTING_ROWS: [&str; 2] = ["media.cocoon_dir", "media.esde_root"];

/// Settings row: the user turned the weekly backup on (`1`) or left it off (`0`).
pub const SETTING_AUTOMATIC: &str = "backup.automatic";

/// Settings row: the folder the user chose for backups, a path or a SAF tree URI; absent means
/// [`DEFAULT_DIR`].
pub const SETTING_FOLDER: &str = "backup.folder";

/// Folder inside the app data folder where a restore unpacks the archive before replacing
/// anything. A restore that stops leaves it behind and the next one clears it.
pub const RESTORE_STAGING_DIR: &str = "restore-staging";

/// Suffix of what a restore moves aside while it replaces a file or a folder, so it can put it
/// back if a later step fails.
pub const ASIDE_SUFFIX: &str = ".pre-restore";

/// Entries a backup may declare. A backup of a big library with its art has tens of thousands
/// of files; this stops a corrupt or hostile manifest, not a real one.
pub const MAX_ENTRIES: usize = 2_000_000;

/// Bytes the manifest of a backup may have (64 MiB: two million entries are about that).
pub const MAX_MANIFEST_BYTES: u64 = 64 * 1024 * 1024;

/// Bytes a backup may expand to (512 GiB), checked on what is really read: a bound against an
/// archive that lies about its sizes, far above any real vault.
pub const MAX_RESTORE_BYTES: u64 = 512 * 1024 * 1024 * 1024;

/// Bytes read or written at a time (256 KiB), also the granularity of the progress events.
pub const CHUNK_BYTES: usize = 256 * 1024;

/// Compression level of the files in a backup (deflate, 1 to 9). Level 3 is fast and still
/// shrinks the database and the JSON; art and audio are already compressed and gain nothing
/// from more.
pub const COMPRESSION_LEVEL: i64 = 3;

/// Files of this size and above are written as Zip64 entries (4 GiB: the limit of the plain
/// format).
pub const ZIP64_THRESHOLD_BYTES: u64 = 4 * 1024 * 1024 * 1024 - 1;
