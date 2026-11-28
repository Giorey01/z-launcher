//! Achievements: the RetroAchievements hash of a game, the achievements of RetroAchievements
//! and of Steam, and the matching of a game with its set.
//!
//! - [`hash`] binds the hashing code of rcheevos (MIT, vendored in `third_party/rcheevos`) and
//!   hashes a ROM the way RetroAchievements identifies it, from a file or from inside a zip, 7z or
//!   RAR;
//! - [`console`] maps a platform id to the RetroAchievements console it hashes as;
//! - [`ra`] is the RetroAchievements Web API: the game of a hash, a game's achievements with
//!   the user's progress, and the game list of a console for matching by hand;
//! - [`steam`] is the Steam Web API: the achievements and the schema of an app;
//! - [`model`] is what both give, in one shape the app draws.
//!
//! Everything is synchronous over [`zl_net::HttpClient`], so the tests run on the mock client.
#![warn(
    missing_docs,
    clippy::missing_docs_in_private_items,
    clippy::too_many_lines,
    clippy::cognitive_complexity
)]

pub mod console;
mod ffi;
pub mod hash;
pub mod model;
pub mod ra;
pub mod steam;

pub use console::{console_of, platforms};
pub use hash::{hash_archive, hash_buffer, hash_file, hash_rom, hash_rom_in, HashFailure};
pub use model::{Achievement, AchievementSet, Source};
pub use ra::{search, RaClient, RaError, RaGameHit};
pub use steam::{SteamAchError, SteamAchievements};
