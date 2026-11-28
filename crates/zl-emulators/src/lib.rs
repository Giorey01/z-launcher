//! The emulator manager (RF-12): which emulators have a newer official release than the one
//! installed, and the APK of that release downloaded and checked.
//!
//! The release sources are data in `emulators.json` (`zl-platforms`): GitHub releases, a Forgejo
//! forge or a download index. This crate asks them gently (saved answers, `ETag`, one stop at the
//! first refusal of a host), compares versions number by number and reports a state per emulator.
//! It never installs anything: Android's installer does that, with the user's consent.
//!
//! Synchronous, like the rest of the core. Statuses and problems are codes; the app writes the
//! words.
#![warn(
    missing_docs,
    clippy::missing_docs_in_private_items,
    clippy::too_many_lines,
    clippy::cognitive_complexity
)]

mod apk;
mod cache;
mod checker;
mod feeds;
mod lookup;
mod model;
mod version;

pub use apk::{apk_dir, fetch_apk, ApkError};
pub use cache::Cache;
pub use checker::check;
pub use lookup::{Fetcher, Lookup, Mode};
pub use model::{EmulatorUpdate, InstalledPackage, LatestRelease, Problem, UpdateState};
