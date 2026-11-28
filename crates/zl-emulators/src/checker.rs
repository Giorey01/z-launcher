//! The list the "Updates" screen shows: every emulator of the database that has a release source,
//! with the installed version compared to the latest one, installed first and updates on top.

use std::collections::HashSet;

use regex::Regex;
use zl_net::HttpClient;
use zl_platforms::{Emulator, PlatformDb, ReleaseSource};

use crate::cache::Cache;
use crate::feeds::request_url;
use crate::lookup::{Fetcher, Lookup, Mode};
use crate::model::{EmulatorUpdate, InstalledPackage, LatestRelease, Problem, UpdateState};
use crate::version::Version;

/// Compares the apps in `installed` with the latest release of every emulator that has a source.
/// `cache` holds the saved answers and is updated; the caller writes it back. `now` is Unix
/// seconds.
pub fn check(
    client: &dyn HttpClient,
    db: &PlatformDb,
    installed: &[InstalledPackage],
    cache: &mut Cache,
    now: u64,
    mode: Mode,
) -> Vec<EmulatorUpdate> {
    let mut fetcher = Fetcher::new(client, cache, now, mode);
    let mut used = HashSet::new();
    let mut list: Vec<EmulatorUpdate> = Vec::new();
    for emulator in db.emulators() {
        let Some(source) = &emulator.release else {
            continue;
        };
        used.insert(request_url(source));
        let here = installed.iter().find(|i| i.package == source.package);
        list.push(entry(emulator, source, here, fetcher.latest(source)));
    }
    fetcher.finish(&used);
    list.sort_by_cached_key(|u| (rank(u), u.name.to_lowercase()));
    list
}

/// Where an entry goes in the list: updates, then the other installed emulators, then the rest.
fn rank(update: &EmulatorUpdate) -> u8 {
    if update.state == UpdateState::UpdateAvailable {
        0
    } else if update.installed_version.is_some() {
        1
    } else {
        2
    }
}

/// One line of the list.
fn entry(
    emulator: &Emulator,
    source: &ReleaseSource,
    installed: Option<&InstalledPackage>,
    lookup: Lookup,
) -> EmulatorUpdate {
    let (state, problem) = match &lookup.latest {
        Some(latest) => {
            let (state, judged) = judge(source, installed, latest);
            (state, judged.or(lookup.problem))
        }
        None if lookup.problem == Some(Problem::NotChecked) => {
            (UpdateState::Unknown, lookup.problem)
        }
        None => (UpdateState::SourceError, lookup.problem),
    };
    EmulatorUpdate {
        emulator_id: emulator.id.clone(),
        name: emulator.name.clone(),
        package: source.package.clone(),
        verified: source.verified,
        note: source.note.clone(),
        installed_version: installed.map(shown_version),
        latest: lookup.latest,
        state,
        problem,
    }
}

/// The version of an installed app as the list shows it: its `versionName`, else its code.
fn shown_version(installed: &InstalledPackage) -> String {
    installed
        .version_name
        .clone()
        .filter(|n| !n.trim().is_empty())
        .unwrap_or_else(|| installed.version_code.to_string())
}

/// Compares the installed app with the latest release: the state and, when it cannot be told,
/// the reason.
fn judge(
    source: &ReleaseSource,
    installed: Option<&InstalledPackage>,
    latest: &LatestRelease,
) -> (UpdateState, Option<Problem>) {
    let Some(app) = installed else {
        return (UpdateState::NotInstalled, None);
    };
    let Ok(pattern) = Regex::new(source.version_pattern()) else {
        return (UpdateState::Unknown, Some(Problem::BadSource));
    };
    let have = app
        .version_name
        .as_deref()
        .and_then(|name| Version::find(&pattern, name));
    let newest = Version::find(&pattern, &latest.version);
    match (have, newest) {
        (Some(have), Some(newest)) if newest > have => (UpdateState::UpdateAvailable, None),
        (Some(_), Some(_)) => (UpdateState::UpToDate, None),
        _ => (UpdateState::Unknown, Some(Problem::VersionUnreadable)),
    }
}
