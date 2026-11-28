//! Jingles (a short sound for a game or a console) and the fades of the launcher's music.

/// Folder of the app's data where the user's jingles are kept, one file per game or console.
pub const JINGLES_DIR_NAME: &str = "jingles";
/// Extensions of audio files accepted as a jingle (what the Android media player reads).
pub const JINGLE_EXTENSIONS: [&str; 6] = ["mp3", "ogg", "wav", "m4a", "flac", "opus"];
/// Largest jingle file accepted, in bytes: a jingle is a few seconds long, a whole album track is
/// a mistake.
pub const JINGLE_MAX_BYTES: u64 = 4 * 1024 * 1024;
/// Time the launcher's music takes to fade to silence when a game starts, in milliseconds: long
/// enough not to cut, short enough that the game does not wait for it.
pub const MUSIC_FADE_OUT_MS: u32 = 600;
/// Time the music takes to come back when the launcher returns, in milliseconds: slower than the
/// fade out so the return is gentle.
pub const MUSIC_FADE_IN_MS: u32 = 1200;
