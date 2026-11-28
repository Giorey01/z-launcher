//! The metadata run as a whole (the orchestrator), apart from what each source asks of its host.

/// The least time (milliseconds) between two progress events of one source while it is running.
/// Sources finish a game in a few milliseconds when they read a local catalogue, and the screen
/// does not need more than a handful of updates a second; the event of a source finishing, and
/// the last game, are never held back.
pub const PROGRESS_MIN_INTERVAL_MS: u64 = 200;

/// How often (milliseconds) a source that waits for another to end looks whether the user
/// cancelled the run.
pub const DEPENDENCY_POLL_MS: u64 = 100;
