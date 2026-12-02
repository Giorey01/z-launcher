//! Screenshots and videos of the games (RF-66): where they are looked for and how a file is
//! matched with the session it was taken in.

/// Folders the screenshots and recordings of Android and of the handhelds land in, under the
/// shared storage. A folder that does not exist is skipped.
pub const CAPTURE_FOLDERS: [&str; 4] = [
    "/storage/emulated/0/Pictures/Screenshots",
    "/storage/emulated/0/DCIM/Screenshots",
    "/storage/emulated/0/Movies",
    "/storage/emulated/0/Movies/Screenrecorder",
];

/// Seconds a file may be dated before the start or after the end of a session and still count
/// as taken in it: a recording is saved when it stops, a screenshot a moment after the press.
pub const CAPTURE_SESSION_GRACE_SECS: i64 = 120;

/// Most files read in one scan, so a folder full of photos cannot stall the run.
pub const MAX_CAPTURES_PER_SCAN: usize = 20_000;
