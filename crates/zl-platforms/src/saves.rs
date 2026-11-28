//! Where an emulator keeps its saves (RF-57, RF-81): the `saves` field of `emulators.json`, as
//! data, so a new emulator or a moved folder needs no new APK. The meaning of every field is in
//! `docs/spec/saves.md`; the core that reads and copies the files is `zl-saves`.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use crate::db::PlatformDb;
use crate::error::DbError;
use crate::model::Emulator;

/// Variables a base folder may use: the storage root, the data folder of the installed package
/// and the package name. A format fact: the saves core implements exactly these.
pub const BASE_VARIABLES: &[&str] = &["storage", "app_data", "package"];

/// Variables a directory or a pattern may use: the file name of the game without extension, the
/// id the game is known by in the emulator's files, and the platform.
pub const GAME_VARIABLES: &[&str] = &["stem", "title_id", "platform"];

/// What a location holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SaveKind {
    /// Files that belong to one game, told by its name or id (`{stem}`, `{title_id}`).
    PerGame,
    /// A block that is not one game's: a memory card, a folder of every save of the emulator.
    Shared,
}

/// One place inside the emulator's base folder that holds saves.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SaveLocation {
    /// Id of the location, unique inside its emulator.
    pub id: String,
    /// Per game or shared.
    pub kind: SaveKind,
    /// Name shown to the user, in English; the apps may translate it.
    pub label: String,
    /// Folder under the base where the search starts; empty means the base itself.
    pub dir: String,
    /// Patterns of the files that belong here, relative to `dir`; empty means everything under it.
    #[serde(default)]
    pub include: Vec<String>,
    /// Patterns left out, relative to `dir`.
    #[serde(default)]
    pub exclude: Vec<String>,
    /// Platforms whose games use this location; empty means every platform the emulator launches.
    #[serde(default)]
    pub platforms: Vec<String>,
}

/// The saves of one emulator.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SaveData {
    /// Id of another emulator whose data this one uses as it is (a fork); nothing else is set.
    #[serde(default)]
    pub inherit: Option<String>,
    /// Candidate base folders, the first that exists wins; the user's own folder comes before them.
    #[serde(default)]
    pub bases: Vec<String>,
    /// A device confirmed the folders and the names.
    #[serde(default)]
    pub verified: bool,
    /// Free note: what the user may need to adjust.
    #[serde(default)]
    pub note: Option<String>,
    /// The places that hold saves.
    #[serde(default)]
    pub locations: Vec<SaveLocation>,
}

impl PlatformDb {
    /// The save data of emulator `id`, following `inherit`; `None` when the emulator is unknown
    /// or has none.
    pub fn save_data(&self, id: &str) -> Option<&SaveData> {
        let data = self.emulator(id)?.saves.as_ref()?;
        match &data.inherit {
            Some(parent) => self.emulator(parent)?.saves.as_ref(),
            None => Some(data),
        }
    }

    /// The emulators that have save data, in database order.
    pub fn emulators_with_saves(&self) -> impl Iterator<Item = &Emulator> {
        self.emulators().iter().filter(|e| e.saves.is_some())
    }
}

/// Builds a [`DbError::Invalid`].
fn invalid(code: &'static str, subject: impl Into<String>) -> DbError {
    DbError::Invalid {
        code,
        subject: subject.into(),
    }
}

/// Checks that every variable of `text` is one of `allowed`; the names it uses are returned.
fn check_template<'a>(
    text: &'a str,
    allowed: &[&str],
    subject: &str,
) -> Result<Vec<&'a str>, DbError> {
    let names = parse_names(text).map_err(|_| invalid("bad_save_template", subject))?;
    match names.iter().find(|n| !allowed.contains(n)) {
        Some(_) => Err(invalid("unknown_save_variable", subject)),
        None => Ok(names),
    }
}

/// The names between braces in `text`; unlike a launch template, any name is accepted here (the
/// caller decides which ones are allowed).
fn parse_names(text: &str) -> Result<Vec<&str>, ()> {
    let mut names = Vec::new();
    let mut rest = text;
    while let Some(open) = rest.find('{') {
        if rest[..open].contains('}') {
            return Err(());
        }
        let after = &rest[open + 1..];
        let close = after.find('}').ok_or(())?;
        let name = &after[..close];
        if name.is_empty() || name.contains('{') {
            return Err(());
        }
        names.push(name);
        rest = &after[close + 1..];
    }
    if rest.contains('}') {
        return Err(());
    }
    Ok(names)
}

/// Whether a directory or pattern is relative and stays under its base: no leading `/`, no `..`,
/// no backslash, no empty segment (an empty text is allowed for `dir`).
fn relative_and_safe(text: &str) -> bool {
    text.is_empty()
        || (!text.starts_with('/')
            && !text.contains('\\')
            && text.split('/').all(|s| !s.is_empty() && s != ".."))
}

/// Checks the saves of every emulator: inheritance, templates, ids and platforms.
pub(crate) fn validate_saves(
    emulators: &[Emulator],
    platform_ids: &HashSet<&str>,
) -> Result<(), DbError> {
    for emu in emulators {
        let Some(data) = &emu.saves else { continue };
        if let Some(parent) = &data.inherit {
            validate_inherit(emulators, &emu.id, data, parent)?;
            continue;
        }
        validate_data(&emu.id, data, platform_ids)?;
    }
    Ok(())
}

/// A fork points at an emulator that has data of its own and sets nothing else.
fn validate_inherit(
    emulators: &[Emulator],
    id: &str,
    data: &SaveData,
    parent: &str,
) -> Result<(), DbError> {
    let target = emulators.iter().find(|e| e.id == parent);
    let parent_ok = target
        .and_then(|e| e.saves.as_ref())
        .is_some_and(|s| s.inherit.is_none());
    let alone = data.bases.is_empty() && data.locations.is_empty() && data.note.is_none();
    if parent == id || !parent_ok || !alone {
        return Err(invalid("bad_save_inherit", id));
    }
    Ok(())
}

/// Checks the bases and the locations of one emulator.
fn validate_data(id: &str, data: &SaveData, platforms: &HashSet<&str>) -> Result<(), DbError> {
    if data.locations.is_empty() {
        return Err(invalid("no_save_locations", id));
    }
    for base in &data.bases {
        check_template(base, BASE_VARIABLES, id)?;
    }
    let mut seen = HashSet::new();
    for loc in &data.locations {
        let subject = format!("{id}/{}", loc.id);
        if loc.id.is_empty() || loc.id.contains('/') || !seen.insert(loc.id.as_str()) {
            return Err(invalid("bad_or_duplicate_save_location", subject));
        }
        validate_location(loc, &subject, platforms)?;
    }
    Ok(())
}

/// Checks one location: safe relative paths, game variables only, and a per-game location that
/// really names its game.
fn validate_location(
    loc: &SaveLocation,
    subject: &str,
    platforms: &HashSet<&str>,
) -> Result<(), DbError> {
    let texts = std::iter::once(&loc.dir)
        .chain(&loc.include)
        .chain(&loc.exclude);
    let mut uses_game = false;
    for text in texts {
        if !relative_and_safe(text) {
            return Err(invalid("unsafe_save_path", subject));
        }
        uses_game |= !check_template(text, GAME_VARIABLES, subject)?
            .iter()
            .all(|n| *n == "platform");
    }
    if loc.kind == SaveKind::PerGame && !uses_game {
        return Err(invalid("per_game_without_game_variable", subject));
    }
    if loc.kind == SaveKind::Shared && uses_game {
        return Err(invalid("shared_with_game_variable", subject));
    }
    if !loc.platforms.iter().all(|p| platforms.contains(p.as_str())) {
        return Err(invalid("unknown_platform", subject));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_between_braces_are_found_and_stray_braces_rejected() {
        assert_eq!(parse_names("{a}/x/{b}"), Ok(vec!["a", "b"]));
        assert_eq!(parse_names("plain"), Ok(vec![]));
        assert!(parse_names("{a").is_err());
        assert!(parse_names("a}").is_err());
        assert!(parse_names("{}").is_err());
        assert!(parse_names("{{a}}").is_err());
    }

    #[test]
    fn launch_templates_are_not_save_templates() {
        // `{rom}` is a launch variable and means nothing for a save location.
        assert_eq!(
            check_template("{rom}", GAME_VARIABLES, "x"),
            Err(invalid("unknown_save_variable", "x"))
        );
    }

    #[test]
    fn paths_must_stay_under_their_base() {
        assert!(relative_and_safe(""));
        assert!(relative_and_safe("nand/user/save"));
        assert!(!relative_and_safe("../x"));
        assert!(!relative_and_safe("/abs"));
        assert!(!relative_and_safe("a//b"));
        assert!(!relative_and_safe("a\\b"));
    }
}
