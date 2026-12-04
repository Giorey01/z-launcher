//! Putting it together for the app: which installed emulators have saves, whether their folders
//! can be read, and the scopes (units) that exist for a game or for a console
//! (`docs/spec/saves.md` §3).

use std::collections::HashMap;

use zl_platforms::{Emulator, InstalledEmulator, PlatformDb, SaveData, SaveKind, SaveLocation};

use crate::access::{FileAccess, Reach, Tier};
use crate::cached::CachedAccess;
use crate::discover::{find_base, still_base};
use crate::error::SaveError;
use crate::found_bases::{FoundBases, Recall};
use crate::locate::{applies_to, location_root, pick_base, scan, BaseEnv, BaseOutcome, Found};
use crate::pattern::GameKey;

/// What the search starts from.
pub struct Env<'a> {
    /// The emulators installed on the device.
    pub installed: &'a [InstalledEmulator],
    /// The folder the user chose for each emulator (by emulator id).
    pub user_folders: &'a HashMap<String, String>,
    /// The ROM folders of the library: searched, with the shared storage, for an emulator whose
    /// folder is not where its data says.
    pub roots: &'a [String],
    /// What earlier searches for the emulators' folders found; `None` searches every time.
    pub found: Option<&'a FoundBases>,
}

/// What is known of one installed emulator that has save data.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmulatorReport {
    /// Emulator id.
    pub id: String,
    /// Display name.
    pub name: String,
    /// Whether its base can be read, or why not.
    pub reach: Reach,
    /// The base folder, when there is one.
    pub base: Option<String>,
    /// The user chose the folder.
    pub user_folder: bool,
    /// A device confirmed the data.
    pub verified: bool,
    /// The database's note.
    pub note: Option<String>,
}

/// One scope that exists: a location of an emulator with the files it holds now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unit {
    /// Emulator id.
    pub emulator: String,
    /// Location id.
    pub location: String,
    /// Label of the location (English).
    pub label: String,
    /// Per game or shared.
    pub kind: SaveKind,
    /// The console the vault lists it under.
    pub platform: String,
    /// Absolute folder the file paths are relative to.
    pub root: String,
    /// The files.
    pub files: Vec<Found>,
}

/// What a gathering found.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Gathered {
    /// Every installed emulator with save data, reachable or not.
    pub reports: Vec<EmulatorReport>,
    /// The scopes of the reachable ones.
    pub units: Vec<Unit>,
    /// Scopes that could not be read: emulator, location, why.
    pub problems: Vec<(String, String, SaveError)>,
}

/// An installed emulator with save data, and the base chosen for it.
type Based<'a> = (EmulatorReport, Option<String>, &'a Emulator);

/// The reports and, for each reachable emulator, its base. An emulator whose folder is not where
/// its data says is searched for; two entries of the data that are the same emulator (the same
/// folder and layout) are listed once.
pub(crate) fn bases<'a>(
    db: &'a PlatformDb,
    access: &dyn FileAccess,
    env: &Env<'_>,
) -> Vec<Based<'a>> {
    let storage = access.state().storage_root;
    let mut out: Vec<Based<'a>> = Vec::new();
    for inst in env.installed {
        let (Some(emu), Some(data)) = (db.emulator(&inst.emulator), db.save_data(&inst.emulator))
        else {
            continue;
        };
        let user = env.user_folders.get(&emu.id).map(String::as_str);
        let base_env = BaseEnv {
            storage: &storage,
            package: inst.packages.first().map(String::as_str),
            user_folder: user,
        };
        let mut outcome = pick_base(access, data, &base_env);
        if outcome == BaseOutcome::Unusable(Reach::FolderNotFound) {
            // A folder another layout already claims is not this emulator's.
            let taken: Vec<String> = out
                .iter()
                .filter(|(r, _, _)| db.save_data(&r.id) != Some(data))
                .filter_map(|(_, b, _)| b.clone())
                .collect();
            outcome = recalled(access, (&emu.id, data), env, &storage, &taken).unwrap_or(outcome);
        }
        let (reach, base) = match outcome {
            BaseOutcome::Found { base, .. } => (Reach::Ready, Some(base)),
            BaseOutcome::Unusable(reason) => (reason, None),
        };
        let twin = base.is_some()
            && out
                .iter()
                .any(|(r, b, _)| *b == base && db.save_data(&r.id) == Some(data));
        if twin {
            continue;
        }
        let report = EmulatorReport {
            id: emu.id.clone(),
            name: emu.name.clone(),
            reach,
            base: base.clone(),
            user_folder: user.is_some_and(|u| !u.is_empty()),
            verified: data.verified,
            note: data.note.clone(),
        };
        out.push((report, base, emu));
    }
    out
}

/// The folder found by searching, when there is one the emulators before have not taken: what an
/// earlier search found, checked again, or a new search, whose answer is remembered.
fn recalled(
    access: &dyn FileAccess,
    (id, data): (&str, &SaveData),
    env: &Env<'_>,
    storage: &str,
    taken: &[String],
) -> Option<BaseOutcome> {
    let Some(memory) = env.found else {
        return discovered(access, data, env, storage, taken);
    };
    match memory.recall(id) {
        Some(Recall::Missed) => return None,
        Some(Recall::Found(base)) if !taken.contains(&base) && still_base(access, data, &base) => {
            return Some(BaseOutcome::Found {
                tier: Tier::of(&base),
                base,
            });
        }
        _ => {}
    }
    let outcome = discovered(access, data, env, storage, taken);
    let base = match &outcome {
        Some(BaseOutcome::Found { base, .. }) => Some(base.as_str()),
        _ => None,
    };
    // A search that could not run (the storage is out of reach) is not a miss.
    if outcome.is_some() || access.state().reach(Tier::of(storage)) == Reach::Ready {
        memory.remember(id, base);
    }
    outcome
}

/// Searches the shared storage and the ROM folders for the folder of an emulator; `None` when the
/// storage cannot be read.
fn discovered(
    access: &dyn FileAccess,
    data: &SaveData,
    env: &Env<'_>,
    storage: &str,
    taken: &[String],
) -> Option<BaseOutcome> {
    let tier = Tier::of(storage);
    if access.state().reach(tier) != Reach::Ready {
        return None;
    }
    let starts: Vec<String> = std::iter::once(storage.to_string())
        .chain(env.roots.iter().cloned())
        .collect();
    find_base(access, data, &starts, taken).map(|base| BaseOutcome::Found { base, tier })
}

/// The console a unit is listed under.
fn vault_platform(loc: &SaveLocation, emu: &Emulator, game: Option<&GameKey>) -> String {
    game.map(|g| g.platform.clone())
        .or_else(|| loc.platforms.first().cloned())
        .or_else(|| emu.platforms.first().cloned())
        .unwrap_or_default()
}

/// Scans one location into a unit, or records why not; locations that do not apply give nothing.
fn add_unit(
    access: &dyn FileAccess,
    emu: &Emulator,
    base: &str,
    loc: &SaveLocation,
    game: Option<&GameKey>,
    into: &mut Gathered,
) {
    match scan(access, base, loc, game) {
        Ok(Some(files)) => {
            let root = location_root(base, loc, game).unwrap_or_else(|| base.to_string());
            into.units.push(Unit {
                emulator: emu.id.clone(),
                location: loc.id.clone(),
                label: loc.label.clone(),
                kind: loc.kind,
                platform: vault_platform(loc, emu, game),
                root,
                files,
            });
        }
        Ok(None) => {}
        Err(e) => into.problems.push((emu.id.clone(), loc.id.clone(), e)),
    }
}

/// The scopes that exist for `game`: its per-game locations and the shared ones of its console.
pub fn game_scopes(
    db: &PlatformDb,
    access: &dyn FileAccess,
    env: &Env<'_>,
    game: &GameKey,
) -> Gathered {
    // Each folder is read once, also by the search for the emulators' folders.
    let cached = CachedAccess::new(access);
    let access: &dyn FileAccess = &cached;
    let mut out = Gathered::default();
    for (report, base, emu) in bases(db, access, env) {
        let reachable = report.reach == Reach::Ready;
        let locations = db
            .save_data(&emu.id)
            .map(|d| d.locations.as_slice())
            .unwrap_or_default();
        let applicable: Vec<&SaveLocation> = locations
            .iter()
            .filter(|l| applies_to(l, &emu.platforms, &game.platform))
            .collect();
        if let (true, Some(base)) = (reachable, base.as_deref()) {
            game_units(access, (emu, base), &applicable, game, &mut out);
        }
        out.reports.push(report);
    }
    out
}

/// The units of a game in one emulator: its per-game locations, then the shared ones. A shared
/// location over the folder of a per-game one that holds the game's files says nothing more of the
/// game (Eden's whole save folder against the game's own): it is left out, so the game has one
/// save and the end of a game does not copy every other game's (`docs/spec/saves.md` §3).
fn game_units(
    access: &dyn FileAccess,
    (emu, base): (&Emulator, &str),
    locations: &[&SaveLocation],
    game: &GameKey,
    out: &mut Gathered,
) {
    let mut own_dirs: Vec<&str> = Vec::new();
    for loc in locations.iter().filter(|l| l.kind == SaveKind::PerGame) {
        let before = out.units.len();
        add_unit(access, emu, base, loc, Some(game), out);
        if out.units[before..].iter().any(|u| !u.files.is_empty()) {
            own_dirs.push(&loc.dir);
        }
    }
    let shared = locations
        .iter()
        .filter(|l| l.kind == SaveKind::Shared && !own_dirs.contains(&l.dir.as_str()));
    for loc in shared {
        add_unit(access, emu, base, loc, None, out);
    }
}

/// Every shared scope of every reachable emulator (the vault's view; per-game scopes are found
/// from their games).
pub fn shared_scopes(db: &PlatformDb, access: &dyn FileAccess, env: &Env<'_>) -> Gathered {
    let cached = CachedAccess::new(access);
    let access: &dyn FileAccess = &cached;
    let mut out = Gathered::default();
    for (report, base, emu) in bases(db, access, env) {
        if let (Reach::Ready, Some(base)) = (report.reach, base.as_deref()) {
            let locations = db
                .save_data(&emu.id)
                .map(|d| d.locations.as_slice())
                .unwrap_or_default();
            for loc in locations.iter().filter(|l| l.kind == SaveKind::Shared) {
                add_unit(access, emu, base, loc, None, &mut out);
            }
        }
        out.reports.push(report);
    }
    out
}

/// The report of every installed emulator that has save data, without scanning anything.
pub fn emulator_reports(
    db: &PlatformDb,
    access: &dyn FileAccess,
    env: &Env<'_>,
) -> Vec<EmulatorReport> {
    bases(db, access, env)
        .into_iter()
        .map(|(r, _, _)| r)
        .collect()
}

#[cfg(test)]
mod tests {
    use std::error::Error;
    use std::fs;

    use super::*;
    use crate::access::{AccessState, LocalFs, ShizukuState};

    /// No folder chosen by the user.
    static NONE: std::sync::LazyLock<HashMap<String, String>> =
        std::sync::LazyLock::new(HashMap::new);

    /// An environment with `installed` emulators, the `folders` chosen and no ROM folder.
    fn env_of<'a>(
        installed: &'a [InstalledEmulator],
        folders: &'a HashMap<String, String>,
    ) -> Env<'a> {
        Env {
            installed,
            user_folders: folders,
            roots: &[],
            found: None,
        }
    }

    /// The embedded database.
    fn db() -> Result<PlatformDb, Box<dyn Error>> {
        Ok(PlatformDb::embedded()?)
    }

    /// An installed emulator with one package.
    fn installed(id: &str, package: &str) -> InstalledEmulator {
        InstalledEmulator {
            emulator: id.into(),
            packages: vec![package.into()],
        }
    }

    /// Writes `files` under `root`.
    fn put(root: &str, files: &[&str]) -> Result<(), Box<dyn Error>> {
        for f in files {
            let p = std::path::Path::new(root).join(f);
            fs::create_dir_all(p.parent().ok_or("no parent")?)?;
            fs::write(p, f)?;
        }
        Ok(())
    }

    #[test]
    fn a_retroarch_game_gets_its_saves_and_states_and_nothing_of_other_games(
    ) -> Result<(), Box<dyn Error>> {
        let dir = tempfile::tempdir()?;
        let root = dir.path().to_string_lossy().into_owned();
        put(
            &root,
            &[
                "RetroArch/saves/Zelda.srm",
                "RetroArch/states/Zelda.state1",
                "RetroArch/states/Zelda.state1.png",
                "RetroArch/saves/Mario.srm",
            ],
        )?;
        let db = db()?;
        let inst = [installed("retroarch", "com.retroarch.aarch64")];
        let env = env_of(&inst, &NONE);
        let key = GameKey {
            stem: "Zelda".into(),
            title_id: None,
            platform: "snes".into(),
        };
        let got = game_scopes(&db, &LocalFs::new(&root), &env, &key);
        assert_eq!(got.reports.len(), 1);
        assert_eq!(got.reports[0].reach, Reach::Ready);
        let names: Vec<(String, Vec<&str>)> = got
            .units
            .iter()
            .map(|u| {
                (
                    u.location.clone(),
                    u.files.iter().map(|f| f.rel.as_str()).collect(),
                )
            })
            .collect();
        assert_eq!(names[0], ("saves".to_string(), vec!["Zelda.srm"]));
        assert_eq!(
            names[1],
            (
                "states".to_string(),
                vec!["Zelda.state1", "Zelda.state1.png"]
            )
        );
        Ok(())
    }

    #[test]
    fn an_emulator_in_android_data_is_unreachable_without_shizuku_and_found_with_it(
    ) -> Result<(), Box<dyn Error>> {
        let dir = tempfile::tempdir()?;
        let root = dir.path().to_string_lossy().into_owned();
        put(
            &root,
            &["Android/data/org.dolphinemu.dolphinemu/files/GC/USA/card.raw"],
        )?;
        let db = db()?;
        let inst = [installed("dolphin", "org.dolphinemu.dolphinemu")];
        let env = env_of(&inst, &NONE);
        let key = GameKey {
            stem: "Melee".into(),
            title_id: None,
            platform: "gc".into(),
        };
        let state = |shizuku| AccessState {
            storage_root: root.clone(),
            all_files: true,
            android_data_direct: false,
            shizuku,
        };
        let without = game_scopes(
            &db,
            &LocalFs::new(&root).with_state(state(ShizukuState::NotInstalled)),
            &env,
            &key,
        );
        assert_eq!(without.reports[0].reach, Reach::ShizukuNotInstalled);
        assert!(without.units.is_empty());
        let with = game_scopes(
            &db,
            &LocalFs::new(&root).with_state(state(ShizukuState::Ready)),
            &env,
            &key,
        );
        assert_eq!(with.reports[0].reach, Reach::Ready);
        let gc = with
            .units
            .iter()
            .find(|u| u.location == "gc")
            .ok_or("no gc unit")?;
        assert_eq!(gc.files.len(), 1);
        assert_eq!(gc.kind, SaveKind::Shared);
        assert!(
            with.units.iter().all(|u| u.location != "wii"),
            "a GameCube game has no Wii saves"
        );
        Ok(())
    }

    #[test]
    fn a_folder_chosen_by_the_user_replaces_the_candidates() -> Result<(), Box<dyn Error>> {
        let dir = tempfile::tempdir()?;
        let root = dir.path().to_string_lossy().into_owned();
        put(&root, &["MyPsp/SAVEDATA/ULUS10041/DATA.BIN"])?;
        let db = db()?;
        let inst = [installed("ppsspp", "org.ppsspp.ppssppgold")];
        let mine = HashMap::from([("ppsspp".to_string(), format!("{root}/MyPsp"))]);
        let env = Env {
            installed: &inst,
            user_folders: &mine,
            roots: &[],
            found: None,
        };
        let key = GameKey {
            stem: "Game".into(),
            title_id: None,
            platform: "psp".into(),
        };
        let got = game_scopes(&db, &LocalFs::new(&root), &env, &key);
        assert!(got.reports[0].user_folder);
        let save = got
            .units
            .iter()
            .find(|u| u.location == "savedata")
            .ok_or("no unit")?;
        assert_eq!(save.files[0].rel, "ULUS10041/DATA.BIN");
        let default_env = env_of(&inst, &NONE);
        let lost = game_scopes(&db, &LocalFs::new(&root), &default_env, &key);
        assert_eq!(lost.reports[0].reach, Reach::FolderNotFound);
        Ok(())
    }

    #[test]
    fn emulators_without_data_or_not_installed_do_not_appear() -> Result<(), Box<dyn Error>> {
        let dir = tempfile::tempdir()?;
        let root = dir.path().to_string_lossy().into_owned();
        let db = db()?;
        let inst = [installed("2600-emu", "com.explusalpha.A2600Emu")];
        let env = env_of(&inst, &NONE);
        let reports = emulator_reports(&db, &LocalFs::new(&root), &env);
        assert!(reports.is_empty());
        Ok(())
    }

    #[test]
    fn the_vault_lists_the_shared_scopes_under_their_console() -> Result<(), Box<dyn Error>> {
        let dir = tempfile::tempdir()?;
        let root = dir.path().to_string_lossy().into_owned();
        put(
            &root,
            &["Android/data/xyz.aethersx2.android/files/memcards/Shared-1.ps2"],
        )?;
        let db = db()?;
        let inst = [installed("nethersx2", "xyz.aethersx2.android")];
        let env = env_of(&inst, &NONE);
        let got = shared_scopes(&db, &LocalFs::new(&root), &env);
        let cards = got
            .units
            .iter()
            .find(|u| u.location == "memcards")
            .ok_or("no cards")?;
        assert_eq!(cards.platform, "ps2");
        assert_eq!(cards.files.len(), 1);
        Ok(())
    }
}
