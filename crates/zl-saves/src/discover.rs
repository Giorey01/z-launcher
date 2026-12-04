//! Finding an emulator's folder where the user put it (`docs/spec/saves.md` §4): many emulators
//! let the user choose it, so no list of paths can name it. The shared storage and the ROM
//! folders of the library are searched for a folder laid out the way the emulator's data says.

use std::collections::{BTreeSet, VecDeque};

use zl_config::saves as cfg;
use zl_platforms::SaveData;

use crate::access::FileAccess;

/// The folders that mark an emulator's base: those of its locations. A folder with several levels
/// is telling on its own; short names (`states`, `memcards`) only count all together. `None` when
/// the layout cannot tell the folder apart from any other.
fn marks(data: &SaveData) -> Option<Vec<Vec<&str>>> {
    let dirs: BTreeSet<&str> = data.locations.iter().map(|l| l.dir.as_str()).collect();
    if dirs.iter().any(|d| d.is_empty() || d.contains('{')) {
        return None;
    }
    let deep: Vec<Vec<&str>> = dirs
        .iter()
        .filter(|d| d.contains('/'))
        .map(|d| vec![*d])
        .collect();
    if !deep.is_empty() {
        return Some(deep);
    }
    (dirs.len() > 1).then(|| vec![dirs.into_iter().collect()])
}

/// Whether `path` is a folder.
fn is_dir(access: &dyn FileAccess, path: &str) -> bool {
    matches!(access.stat(path), Ok(Some(e)) if e.is_dir)
}

/// Whether the folder `base` is laid out as `marks` say.
fn matches_marks(access: &dyn FileAccess, base: &str, marks: &[Vec<&str>]) -> bool {
    marks
        .iter()
        .any(|all| all.iter().all(|d| is_dir(access, &format!("{base}/{d}"))))
}

/// Whether a folder is not worth entering: hidden ones, and the apps' private trees.
fn skipped(name: &str) -> bool {
    name.starts_with('.') || name.eq_ignore_ascii_case("android")
}

/// Whether `base`, found by an earlier search, is still laid out like the base of `data`.
pub(crate) fn still_base(access: &dyn FileAccess, data: &SaveData, base: &str) -> bool {
    marks(data).is_some_and(|m| matches_marks(access, base, &m))
}

/// The first folder under `starts`, nearest first, laid out like the base of `data` and not in
/// `taken` (the bases of other emulators). The search is bounded in depth and in folders read.
pub(crate) fn find_base(
    access: &dyn FileAccess,
    data: &SaveData,
    starts: &[String],
    taken: &[String],
) -> Option<String> {
    let marks = marks(data)?;
    let mut queue: VecDeque<(String, usize)> = starts
        .iter()
        .map(|s| (s.trim_end_matches('/').to_string(), 0))
        .collect();
    let mut read = 0;
    while let Some((folder, depth)) = queue.pop_front() {
        if !taken.contains(&folder) && matches_marks(access, &folder, &marks) {
            return Some(folder);
        }
        if depth == cfg::DISCOVERY_DEPTH || read == cfg::DISCOVERY_MAX_FOLDERS {
            continue;
        }
        read += 1;
        let mut children = access.list(&folder).unwrap_or_default();
        children.retain(|e| e.is_dir && !skipped(&e.name));
        children.sort_by(|a, b| a.name.cmp(&b.name));
        queue.extend(
            children
                .into_iter()
                .map(|e| (format!("{folder}/{}", e.name), depth + 1)),
        );
    }
    None
}
