//! Choosing the layer of a game from `dumpsys SurfaceFlinger --list` (`docs/spec/perf.md` §2.1).
//!
//! Names are matched as text. A line counts for a package when it names the package followed by
//! `/` (so `com.foo` does not match `com.foobar/...`). The surface the game draws on wins over
//! the window around it; layers that only decorate the window are never picked.

use crate::error::PerfError;

/// Parts of a line that mark a layer which does not carry the game's frames.
const NOT_FRAMES: [&str; 5] = [
    "Background for",
    "Bounds for",
    "Task=",
    "ActivityRecord",
    "Dim Layer",
];

/// Whether `line` names `package` as the start of a component (`package/...`).
fn names_package(line: &str, package: &str) -> bool {
    let mut from = 0;
    while let Some(at) = line[from..].find(package) {
        let start = from + at;
        let end = start + package.len();
        let before_ok = line[..start]
            .chars()
            .next_back()
            .is_none_or(|c| !(c.is_alphanumeric() || c == '.' || c == '_'));
        if before_ok && line[end..].starts_with('/') {
            return true;
        }
        from = end;
    }
    false
}

/// How good a layer is for the game, 0 the best; `None` when it is not one to use.
fn preference(line: &str, package: &str) -> Option<u8> {
    if NOT_FRAMES.iter().any(|p| line.contains(p)) || !names_package(line, package) {
        return None;
    }
    let surface = line.contains("SurfaceView[");
    Some(match (surface, line.contains("(BLAST)")) {
        (true, true) => 0,
        (true, false) => 1,
        _ => 2,
    })
}

/// The layer to read the frames of `package` from: the preferred one, the first of its kind in the
/// list. `layer_not_found` when no layer is the game's.
pub fn pick_layer(list: &str, package: &str) -> Result<String, PerfError> {
    if package.is_empty() {
        return Err(PerfError::LayerNotFound);
    }
    list.lines()
        .map(str::trim)
        .filter_map(|line| preference(line, package).map(|rank| (rank, line)))
        .min_by_key(|(rank, _)| *rank)
        .map(|(_, line)| line.to_string())
        .ok_or(PerfError::LayerNotFound)
}
