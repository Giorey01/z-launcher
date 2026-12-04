//! Finding the saves: the base folder of an emulator (`docs/spec/saves.md` §4) and the files of a
//! location that belong to a game or to a shared block (§3).

use zl_config::saves as cfg;
use zl_platforms::{SaveData, SaveKind, SaveLocation};

use crate::access::{Entry, FileAccess, Reach, Tier};
use crate::error::SaveError;
use crate::pattern::{expand_plain, GameKey, Pattern};

/// What the base of an emulator is, or why there is none.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BaseOutcome {
    /// The base folder, absolute, and the level it needs.
    Found {
        /// Absolute path of the base.
        base: String,
        /// Level of the path.
        tier: Tier,
    },
    /// The base cannot be used: the reach code says why.
    Unusable(Reach),
}

/// What the choice of a base starts from.
#[derive(Debug, Clone, Copy)]
pub struct BaseEnv<'a> {
    /// Root of the shared storage.
    pub storage: &'a str,
    /// The installed package of the emulator, when there is one.
    pub package: Option<&'a str>,
    /// The folder the user chose for the emulator, when they did.
    pub user_folder: Option<&'a str>,
}

/// A file of a location: path relative to its `dir`, and its size and time.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    /// Path relative to the `dir` of the location, with `/`.
    pub rel: String,
    /// Size in bytes.
    pub size: u64,
    /// Modification time, Unix milliseconds.
    pub mtime_ms: i64,
}

/// A base template with its variables filled; `None` when it needs a package that is not installed.
fn expand_base(template: &str, env: &BaseEnv<'_>) -> Option<String> {
    let mut text = template.replace("{storage}", env.storage);
    if text.contains("{app_data}") || text.contains("{package}") {
        let package = env.package?;
        text = text
            .replace(
                "{app_data}",
                &format!("{}/Android/data/{package}", env.storage),
            )
            .replace("{package}", package);
    }
    Some(text.trim_end_matches('/').to_string())
}

/// Chooses the base of an emulator: the user's folder, else the first candidate whose level can be
/// read and that exists. A candidate out of reach is remembered: when no other exists, the reason
/// is that candidate's reach code, otherwise the folder is simply not found.
pub fn pick_base(access: &dyn FileAccess, data: &SaveData, env: &BaseEnv<'_>) -> BaseOutcome {
    let state = access.state();
    if let Some(folder) = env.user_folder.filter(|f| !f.is_empty()) {
        let base = folder.trim_end_matches('/').to_string();
        let tier = Tier::of(&base);
        return match state.reach(tier) {
            Reach::Ready => BaseOutcome::Found { base, tier },
            blocked => BaseOutcome::Unusable(blocked),
        };
    }
    let mut blocked = None;
    for template in &data.bases {
        let Some(base) = expand_base(template, env) else {
            continue;
        };
        let tier = Tier::of(&base);
        match state.reach(tier) {
            Reach::Ready if holds(access, &base, data) => return BaseOutcome::Found { base, tier },
            Reach::Ready => {}
            reason => blocked = blocked.or(Some(reason)),
        }
    }
    BaseOutcome::Unusable(blocked.unwrap_or(Reach::FolderNotFound))
}

/// Whether the candidate `base` is the emulator's folder: it exists and holds the folder of one
/// of the locations. An app's data folder may exist while the user keeps the saves elsewhere.
/// A location at the base itself, or whose folder depends on the game, cannot tell.
fn holds(access: &dyn FileAccess, base: &str, data: &SaveData) -> bool {
    exists(access, base)
        && data.locations.iter().any(|l| {
            l.dir.is_empty() || l.dir.contains('{') || exists(access, &format!("{base}/{}", l.dir))
        })
}

/// Whether `path` is a folder that can be read.
fn exists(access: &dyn FileAccess, path: &str) -> bool {
    matches!(access.stat(path), Ok(Some(e)) if e.is_dir)
}

/// Whether the location applies to a game of `platform`: the location names it, or names none
/// and the emulator launches it (`emulator_platforms`).
pub fn applies_to(loc: &SaveLocation, emulator_platforms: &[String], platform: &str) -> bool {
    let list = if loc.platforms.is_empty() {
        emulator_platforms
    } else {
        &loc.platforms
    };
    list.iter().any(|p| p == platform)
}

/// The files of `loc` under `base`. `key` is the game for a per-game location; a shared one
/// ignores it. `Ok(None)` when a variable has no value (the location does not apply to the game),
/// an empty list when the folder is not there yet.
pub fn scan(
    access: &dyn FileAccess,
    base: &str,
    loc: &SaveLocation,
    key: Option<&GameKey>,
) -> Result<Option<Vec<Found>>, SaveError> {
    if loc.kind == SaveKind::PerGame && key.is_none() {
        return Ok(None);
    }
    let Some(root) = location_root(base, loc, key) else {
        return Ok(None);
    };
    let Some(include) = compile_all(&loc.include, key) else {
        return Ok(None);
    };
    let exclude = compile_all(&loc.exclude, key).unwrap_or_default();
    let mut found = Vec::new();
    match walk(access, &root, "", 0, &mut found) {
        Ok(()) => {}
        Err(SaveError::ReadFailed) if !exists(access, &root) => return Ok(Some(Vec::new())),
        Err(e) => return Err(e),
    }
    found.retain(|f| {
        (include.is_empty() || include.iter().any(|p| p.matches(&f.rel)))
            && !exclude.iter().any(|p| p.matches(&f.rel))
    });
    if found.len() > cfg::MAX_SCOPE_FILES {
        return Err(SaveError::TooLarge);
    }
    found.sort_by(|a, b| a.rel.cmp(&b.rel));
    Ok(Some(found))
}

/// The absolute folder a location searches; `None` when a variable of `dir` has no value.
pub fn location_root(base: &str, loc: &SaveLocation, key: Option<&GameKey>) -> Option<String> {
    let dir = expand_plain(&loc.dir, key)?;
    Some(if dir.is_empty() {
        base.to_string()
    } else {
        format!("{base}/{dir}")
    })
}

/// Compiles every pattern; `None` when one does not apply (a variable has no value).
fn compile_all(templates: &[String], key: Option<&GameKey>) -> Option<Vec<Pattern>> {
    templates.iter().map(|t| Pattern::compile(t, key)).collect()
}

/// Collects the files under `dir`, `rel` being the path so far, down to the depth limit.
fn walk(
    access: &dyn FileAccess,
    dir: &str,
    rel: &str,
    depth: usize,
    out: &mut Vec<Found>,
) -> Result<(), SaveError> {
    for entry in access.list(dir)? {
        let path = if rel.is_empty() {
            entry.name.clone()
        } else {
            format!("{rel}/{}", entry.name)
        };
        if entry.is_dir {
            if depth < cfg::MAX_WALK_DEPTH {
                walk(
                    access,
                    &format!("{dir}/{}", entry.name),
                    &path,
                    depth + 1,
                    out,
                )?;
            }
        } else {
            out.push(found_of(path, &entry));
        }
        if out.len() > cfg::MAX_SCOPE_FILES {
            return Err(SaveError::TooLarge);
        }
    }
    Ok(())
}

/// The record of a file entry.
fn found_of(rel: String, entry: &Entry) -> Found {
    Found {
        rel,
        size: entry.size,
        mtime_ms: entry.mtime_ms,
    }
}

#[cfg(test)]
mod tests {
    use std::error::Error;
    use std::fs;

    use super::*;
    use crate::access::{AccessState, LocalFs, ShizukuState};

    /// A one-location emulator.
    fn data(bases: &[&str], kind: SaveKind, dir: &str, include: &[&str]) -> SaveData {
        SaveData {
            bases: bases.iter().map(ToString::to_string).collect(),
            locations: vec![SaveLocation {
                id: "a".into(),
                kind,
                label: "A".into(),
                dir: dir.into(),
                include: include.iter().map(ToString::to_string).collect(),
                exclude: vec![],
                platforms: vec![],
            }],
            ..SaveData::default()
        }
    }

    /// Writes `files` (relative paths) under `root`.
    fn put(root: &std::path::Path, files: &[&str]) -> Result<(), Box<dyn Error>> {
        for f in files {
            let p = root.join(f);
            fs::create_dir_all(p.parent().ok_or("no parent")?)?;
            fs::write(p, f)?;
        }
        Ok(())
    }

    /// An environment over a temporary storage root.
    fn env<'a>(root: &'a str, package: Option<&'a str>) -> BaseEnv<'a> {
        BaseEnv {
            storage: root,
            package,
            user_folder: None,
        }
    }

    #[test]
    fn the_first_candidate_that_exists_wins_and_the_user_folder_beats_all(
    ) -> Result<(), Box<dyn Error>> {
        let dir = tempfile::tempdir()?;
        let root = dir.path().to_string_lossy().into_owned();
        put(dir.path(), &["B/x", "C/x", "mine/x"])?;
        let d = data(
            &["{storage}/A", "{storage}/B", "{storage}/C"],
            SaveKind::Shared,
            "",
            &[],
        );
        let fs = LocalFs::new(&root);
        let b = BaseOutcome::Found {
            base: format!("{root}/B"),
            tier: Tier::Direct,
        };
        assert_eq!(pick_base(&fs, &d, &env(&root, None)), b);
        let mine = format!("{root}/mine");
        let user = BaseEnv {
            user_folder: Some(&mine),
            ..env(&root, None)
        };
        assert_eq!(
            pick_base(&fs, &d, &user),
            BaseOutcome::Found {
                base: mine.clone(),
                tier: Tier::Direct
            }
        );
        Ok(())
    }

    #[test]
    fn app_data_needs_the_package_and_a_blocked_candidate_gives_its_reason(
    ) -> Result<(), Box<dyn Error>> {
        let dir = tempfile::tempdir()?;
        let root = dir.path().to_string_lossy().into_owned();
        put(dir.path(), &["Android/data/p.q/files/GC/c.raw"])?;
        let d = data(&["{app_data}/files"], SaveKind::Shared, "GC", &[]);
        let open = LocalFs::new(&root);
        let base = format!("{root}/Android/data/p.q/files");
        assert_eq!(
            pick_base(&open, &d, &env(&root, Some("p.q"))),
            BaseOutcome::Found {
                base,
                tier: Tier::Restricted
            }
        );
        assert_eq!(
            pick_base(&open, &d, &env(&root, None)),
            BaseOutcome::Unusable(Reach::FolderNotFound)
        );
        let closed = LocalFs::new(&root).with_state(AccessState {
            storage_root: root.clone(),
            all_files: true,
            android_data_direct: false,
            shizuku: ShizukuState::NotRunning,
        });
        assert_eq!(
            pick_base(&closed, &d, &env(&root, Some("p.q"))),
            BaseOutcome::Unusable(Reach::ShizukuNotRunning)
        );
        Ok(())
    }

    #[test]
    fn a_game_gets_only_its_own_files_at_any_depth() -> Result<(), Box<dyn Error>> {
        let dir = tempfile::tempdir()?;
        let root = dir.path().to_string_lossy().into_owned();
        put(
            dir.path(),
            &[
                "saves/Zelda.srm",
                "saves/core/Zelda.SRM",
                "saves/Zelda 2.srm",
                "saves/Mario.srm",
                "saves/Zelda.rtc",
            ],
        )?;
        let d = data(
            &["{storage}"],
            SaveKind::PerGame,
            "saves",
            &["**/{stem}.srm", "**/{stem}.rtc"],
        );
        let key = GameKey {
            stem: "Zelda".into(),
            title_id: None,
            platform: "snes".into(),
        };
        let found = scan(&LocalFs::new(&root), &root, &d.locations[0], Some(&key))?
            .ok_or("not applicable")?;
        let rels: Vec<&str> = found.iter().map(|f| f.rel.as_str()).collect();
        assert_eq!(rels, vec!["Zelda.rtc", "Zelda.srm", "core/Zelda.SRM"]);
        Ok(())
    }

    #[test]
    fn a_game_without_its_id_or_a_missing_folder_is_not_an_error() -> Result<(), Box<dyn Error>> {
        let dir = tempfile::tempdir()?;
        let root = dir.path().to_string_lossy().into_owned();
        let fs = LocalFs::new(&root);
        let d = data(
            &["{storage}"],
            SaveKind::PerGame,
            "nand",
            &["**/{title_id}/**"],
        );
        let key = GameKey {
            stem: "g".into(),
            title_id: None,
            platform: "switch".into(),
        };
        assert_eq!(scan(&fs, &root, &d.locations[0], Some(&key))?, None);
        let with_id = GameKey {
            title_id: Some("0100AA".into()),
            ..key
        };
        assert_eq!(
            scan(&fs, &root, &d.locations[0], Some(&with_id))?,
            Some(vec![])
        );
        assert_eq!(scan(&fs, &root, &d.locations[0], None)?, None);
        Ok(())
    }

    #[test]
    fn a_shared_location_takes_every_file_when_it_lists_no_pattern_and_honours_exclude(
    ) -> Result<(), Box<dyn Error>> {
        let dir = tempfile::tempdir()?;
        let root = dir.path().to_string_lossy().into_owned();
        put(
            dir.path(),
            &["memcards/a.ps2", "memcards/b.ps2", "memcards/thumb.png"],
        )?;
        let mut d = data(&["{storage}"], SaveKind::Shared, "memcards", &[]);
        d.locations[0].exclude = vec!["*.png".into()];
        let found = scan(&LocalFs::new(&root), &root, &d.locations[0], None)?.ok_or("na")?;
        assert_eq!(
            found.iter().map(|f| f.rel.as_str()).collect::<Vec<_>>(),
            vec!["a.ps2", "b.ps2"]
        );
        Ok(())
    }

    #[test]
    fn platforms_decide_whether_a_location_applies() {
        let mut loc = data(&[], SaveKind::Shared, "", &[]).locations.remove(0);
        let emulator = vec!["ps2".to_string(), "psx".to_string()];
        assert!(applies_to(&loc, &emulator, "psx"));
        assert!(!applies_to(&loc, &emulator, "snes"));
        loc.platforms = vec!["ps2".into()];
        assert!(applies_to(&loc, &emulator, "ps2"));
        assert!(!applies_to(&loc, &emulator, "psx"));
    }
}
